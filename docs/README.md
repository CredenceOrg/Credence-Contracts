# Credence Contracts — Documentation Index

This directory contains all design docs, API references, and operational guides for the Credence Soroban contracts.

## Core Concepts

| Document | Audience | Summary |
|---|---|---|
| [architecture.md](architecture.md) | Contributor / Operator | System-wide component diagram, data flows, trust boundaries |
| [cross-contract-call-graph.md](cross-contract-call-graph.md) | Contributor / Integrator | Cross-contract call paths, authorization checkpoints, and the end-to-end lifecycle regression flow |

## Per-crate entrypoint guides

These compact pages list the main public entrypoints, required roles, and backend integration notes for each contract crate. They are intended to be quick review aids for contributors and downstream integrators.

- [credence-bond.md](credence-bond.md)
- [credence-delegation.md](credence-delegation.md)
- [credence-timelock.md](credence-timelock.md)
| [access-control.md](access-control.md) | Contributor / Integrator | RBAC modifiers, entrypoint authority matrix, event schemas |
| [CONSTRUCTOR_PATTERNS.md](CONSTRUCTOR_PATTERNS.md) | Contributor | One-shot `initialize` pattern: re-init guard, auth, storage, event |
| [DEDUP_POLICY.md](DEDUP_POLICY.md) | Contributor | When we dedupe input, when we reject on duplicate, and why |
| [admin-roles.md](admin-roles.md) | Operator / Integrator | Hierarchical admin system (SuperAdmin / Admin / Operator), assignment, suspension, rotation |
| [HISTORICAL_ROLES.md](HISTORICAL_ROLES.md) | Operator / Auditor | How role assignments are tracked over time, event stream for indexing, audit queries |
| [governance.md](governance.md) | Operator | Multi-sig pause, emergency mode, upgrade flow |
| [upgrade.md](UPGRADE.md) | Operator | Contract upgrade procedure, data migration, verification |
| [BYTES32_CANONICALISATION.md](BYTES32_CANONICALISATION.md) | Contributor / Integrator | Canonicalisation rules for BytesN<32> and zero value rejection |
| [TIME_UNITS.md](TIME_UNITS.md) | Contributor | Time representation (seconds, days, epochs) and mocking time in tests |
| [ADMIN_EPOCHS.md](ADMIN_EPOCHS.md) | Contributor | Admin pause-proposal epochs: motivation, bumping cadence, stale-epoch guard |
| [SIGNER_EPOCHS.md](SIGNER_EPOCHS.md) | Contributor | Multisig signer pause-proposal epochs: motivation, bumping cadence, `StaleSignerEpoch` guard |

## Bond Contract (`credence_bond`)

| Document | Audience | Summary |
|---|---|---|
| [credence-bond.md](credence-bond.md) | Integrator | High-level overview of the identity bond contract |
| [credence_bond_api.md](credence_bond_api.md) | Integrator | Complete API reference (entrypoints, types, errors) |
| [BOND_ISSUANCE.md](BOND_ISSUANCE.md) | Contributor | Who can call `create_bond`/`top_up` and the conditions enforced |
| [bond-state-transitions.md](bond-state-transitions.md) | Contributor | State machine for bond lifecycle |
| [tier-system.md](tier-system.md) | Contributor / Operator | Auto-upgrade/downgrade tier logic |
| [rolling-bonds.md](rolling-bonds.md) | Integrator | `request_withdrawal` / `renew_if_rolling` flow |
| [early-exit.md](early-exit.md) | Integrator | Penalty calculation, treasury routing |
| [slashing.md](slashing.md) | Contributor / Operator | Slash entrypoints, available-balance enforcement |
| [slashing-history.md](slashing-history.md) | Integrator / Auditor | Append-only slash record storage |
| [withdrawal.md](withdrawal.md) | Integrator | Normal and early withdrawal flows |
| [bond-invariants.md](bond-invariants.md) | Contributor | Mathematical invariants tested in fuzz suite |
| [bond-upgrade-auth-checklist.md](bond-upgrade-auth-checklist.md) | Operator / Auditor | Pre-upgrade authorization & safety checklist |
| [bond-drift-detection.md](bond-drift-detection.md) | Operator | Detecting storage drift across deployments |
| [bond-introspection.md](bond-introspection.md) | Integrator | Read-only view functions |
| [bond-crate-layout.md](bond-crate-layout.md) | Contributor | Module map, public re-exports |
| [bond-token-custody.md](bond-token-custody.md) | Operator | Token custody semantics during bond lifecycle |
| [fixed-duration-bond.md](fixed-duration-bond.md) | Integrator | Non-rolling bond variant |
| [multi-identity-bonds.md](multi-identity-bonds.md) | Integrator | Multiple identities per bond |
| [budget-ceilings.md](budget-ceilings.md) | Operator | Protocol fee caps |
| [cooldown.md](cooldown.md) | Integrator | Cooldown periods between operations |
| [expiry-boundaries.md](expiry-boundaries.md) | Contributor | Ledger timestamp edge cases |
| [fees.md](fees.md) | Integrator | Fee calculation and collection |
| [fund-flow.md](fund-flow.md) | Operator | Token flows through the contract |
| [liquidation.md](liquidation.md) | Operator | Liquidation mechanics |
| [SNAPSHOT_GENERATIONS.md](SNAPSHOT_GENERATIONS.md) | Operator | Liquidation-scan snapshot generations: semantics and when they bump |
| [treasury.md](treasury.md) | Operator | Treasury configuration and sweeping |
| [TREASURY_INVARIANTS.md](TREASURY_INVARIANTS.md) | Contributor / Auditor | Treasury flow invariants and balance tracking |
| [weighted-attestations.md](weighted-attestations.md) | Contributor | Attestation weighting system |

## Delegation Contract (`credence_delegation`)

| Document | Audience | Summary |
|---|---|---|
| [delegation.md](delegation.md) | Integrator | Delegation types, expiry, revocation, cleanup |
| [credence_delegation_api.md](credence_delegation_api.md) | Integrator | Full API reference |
| [delegation-failure-modes.md](delegation-failure-modes.md) | Contributor | Error code taxonomy, replay protection |
| [delegation-summary-view.md](delegation-summary-view.md) | Integrator | Aggregated delegation queries |
| [LEASE_SIGNATURES.md](LEASE_SIGNATURES.md) | Integrator | Signature format, scheme tags, and verification model for relayed lease-style payloads |

## Events & Indexing

| Document | Audience | Summary |
|---|---|---|
| [EVENTS.md](EVENTS.md) | Integrator / Indexer | Canonical event catalog with topics and payloads |
| [event-indexing.md](event-indexing.md) | Backend Consumer / Indexer | Indexing guidance, idempotency patterns, versioning strategy, query patterns |
| [EVENT_INDEXING_MIGRATION.md](EVENT_INDEXING_MIGRATION.md) | Operator | Migration guide for indexer schema changes |
| [indexer-replay-contract.md](indexer-replay-contract.md) | Operator | Replay contract for backfilling |

## Security & Threat Modeling

| Document | Audience | Summary |
|---|---|---|
| [security.md](security.md) | Contributor / Auditor | Security model, trust assumptions |
| [THREAT_MODEL.md](THREAT_MODEL.md) | Auditor | STRIDE analysis, mitigations |
| [auth-tree-threats.md](auth-tree-threats.md) | Auditor | Auth tree specific threats |
| [credence_bond ATTACK_TREE](../contracts/credence_bond/docs/ATTACK_TREE.md) | Contributor / Auditor | Per-entrypoint STRIDE attack tree for the bond contract |
| [credence_delegation ATTACK_TREE](../contracts/credence_delegation/docs/ATTACK_TREE.md) | Contributor / Auditor | Per-entrypoint STRIDE attack tree for the delegation contract |
| [reentrancy.md](reentrancy.md) | Contributor | Reentrancy guards, patterns |
| [arbitration.md](arbitration.md) | Contributor | Dispute resolution flow |
| [dispute-resolution.md](dispute-resolution.md) | Integrator | Arbitration API |
| [emergency.md](emergency.md) | Operator | Emergency mode, drain, audit log |
| [emergency-drain.md](emergency-drain.md) | Operator | Emergency withdrawal procedure |
| [pause-proposal-view.md](pause-proposal-view.md) | Integrator | Pause multi-sig proposal view |
| [pause-signer-invariant.md](pause-signer-invariant.md) | Contributor | Pause signer guarantees |
| [pause-state-snapshots.md](pause-state-snapshots.md) | Contributor | Pause state serialization |
| [SECURITY_SCANNING.md](SECURITY_SCANNING.md) | Contributor | `cargo audit` workflow, triage |

## Operations & Deployment

| Document | Audience | Summary |
|---|---|---|
| [DEPLOYMENT.md](DEPLOYMENT.md) | Operator | Testnet/mainnet deploy runbook, cross-contract wiring |
| [admin-cli.md](admin-cli.md) | Operator | CLI for admin operations |
| [STORAGE_KEYS.md](STORAGE_KEYS.md) | Contributor / Operator | Storage key enum, TTL policies |
| [STORAGE_KEY_LAYOUT.md](STORAGE_KEY_LAYOUT.md) | Contributor | Per-contract storage key catalog and collision-safety rules |
| [storage-ttl.md](storage-ttl.md) | Contributor | TTL extension strategies |
| [wasm-reproducibility.md](wasm-reproducibility.md) | Operator | Reproducible build verification |
| [wasm-size-budget.md](wasm-size-budget.md) | Contributor | Per-contract size ceilings, CI gate |

## Testing & Quality

| Document | Audience | Summary |
|---|---|---|
| [testing.md](testing.md) | Contributor | Test organization, patterns, coverage |
| [TEST_HELPER_LIBRARY.md](TEST_HELPER_LIBRARY.md) | Contributor | Available test helpers in the `testutils` crate and feature-gated helpers |
| [doctest-style.md](doctest-style.md) | Contributor | Doc-test conventions |
| [fuzz-testing.md](fuzz-testing.md) | Contributor | Cargo-fuzz targets, invariants |
| [chaos-testing.md](chaos-testing.md) | Contributor | Chaos engineering scenarios |
| [differential-testing.md](differential-testing.md) | Contributor | Cross-implementation diff testing |
| [tier-fuzz.md](tier-fuzz.md) | Contributor | Tier system fuzz invariants |

## Reference & Utilities

| Document | Audience | Summary |
|---|---|---|
| [datakey-fingerprint.md](datakey-fingerprint.md) | Contributor | Storage key fingerprinting for upgrades |
| [ARITHMETIC_HELPERS.md](ARITHMETIC_HELPERS.md) | Contributor | Complete reference for all `credence_math` arithmetic helpers, rounding modes, and overflow semantics |
| [decimal-handling.md](decimal-handling.md) | Contributor | Fixed-point arithmetic patterns |
| [PERCENT_SPLIT_MODEL.md](PERCENT_SPLIT_MODEL.md) | Integrator | Multi-recipient percent splits in bps; must sum to 10_000 |
| [error-codes-wire.md](error-codes-wire.md) | Integrator | On-chain error code → off-chain mapping |
| [errors.md](errors.md) | Contributor | Error enum definitions |
| [proposal-id-derivation.md](proposal-id-derivation.md) | Contributor | Deterministic proposal ID scheme |
| [registry.md](registry.md) | Integrator | Contract registry pattern |
| [signature-scheme-upgrade.md](signature-scheme-upgrade.md) | Contributor | Ed25519 → secp256k1 migration plan |
| [status-snapshot.md](status-snapshot.md) | Integrator | On-chain status snapshots |
| [supported-tokens.md](supported-tokens.md) | Operator | Allowlisted token configuration |
| [templates.md](templates.md) | Contributor | Contract starter, accrual helper, and accrual test templates |
| [token-integration.md](token-integration.md) | Integrator | Adding new token types |
| [verifiers.md](verifiers.md) | Integrator | Verifier registration and stake |
| [arbitration_api.md](arbitration_api.md) | Integrator | Arbitration contract API |
| [credence-timelock.md](credence-timelock.md) | Integrator | Timelock contract |
| [multisig.md](multisig.md) | Integrator | Multi-sig wallet contract |
| [migration-prohibitions.md](migration-prohibitions.md) | Contributor | What we forbid during migrations: error code renumbering, storage key changes, event topic shifts, and other silent breakage |
| [known-simplifications.md](known-simplifications.md) | Contributor / Auditor | Intentional simplifications and production paths |

## Benchmarks

| Document | Audience | Summary |
|---|---|---|
| [GAS_BUDGET_BREAKDOWN.md](GAS_BUDGET_BREAKDOWN.md) | Contributor | Per-contract gas cost tables for every entrypoint |
| [bond_gas_benchmarks.md](bond_gas_benchmarks.md) | Contributor | Bond contract gas costs |
| [dispute_resolution_gas_benchmarks.md](dispute_resolution_gas_benchmarks.md) | Contributor | Arbitration gas costs |

## Contributing

See [CONTRIBUTING.md](../CONTRIBUTING.md) for code style, testing requirements,
and PR process. Maintainer review and routine contributor support hours are
defined in [BUSINESS_HOURS.md](BUSINESS_HOURS.md).

## Quick Links

- [Root README](../README.md) — Workspace overview, build/test commands
- [CHANGELOG.md](../CHANGELOG.md) — Release history
