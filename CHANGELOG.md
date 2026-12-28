# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- **Checked business-day arithmetic** (`credence_math`): Added `Timestamp::checked_add_business_days(t, n)` that returns `ContractError::Overflow` instead of trapping on overflow; deprecated `Timestamp::add_business_days` now delegates to it. Removed the duplicate `SECONDS_PER_DAY` constant in `timestamp.rs` in favor of `time::SECONDS_PER_DAY` (closes #1892).
- **Dispute storage TTL** (`dispute_resolution`): Split the single 3,600-ledger TTL into instance and persistent threshold/extend-to pairs that match `arbitration` and `credence_registry` (3,110,400 ledgers, ~180 days), so a dispute and its arbitration binding are not archived before a ruling can be finalized (closes #1877).

- **`fixed_duration_bond` treasury routing** (`fixed_duration_bond`): `collect_fees` now pays the address stored in `FeeConfig.treasury` instead of an arbitrary caller-supplied `recipient`; passing an arbitrary address is no longer possible. Returns `TreasuryNotConfigured` (223) when no fee config exists. `FixedBond` gains a `penalty_treasury: Option<Address>` field snapshotted at creation so `withdraw_early` always routes the penalty to the treasury that was configured when the bond was made — a later `set_penalty_config` call cannot reroute an existing bond's penalty. The `bond_early_exit` event data now includes the resolved treasury address; `fees_collected` event data now carries the fee treasury instead of a recipient. `fixed_duration_bond` added to `scripts/ci-gated-packages.txt`. (Closes #treasury-routing.)

### Changed

- **Timelock timing bounds**: Bound grace periods to one hour–30 days and queue delays to at most 365 days, returning `ParameterOutOfBounds` for excessive values while preserving the short-delay error (#1960).

- **Treasury lint cleanup** (`credence_treasury`): Removed crate-wide lint suppressions and fixed compiler/Clippy warnings without changing contract behavior (closes #1956).
- **Breaking wire change — renumbered error discriminants** (`credence_errors`, `credence_arbitration`, `credence_dispute_resolution`): Resolved discriminant collisions across `ContractError`, `ArbitrationError`, and `DisputeError`. Indexers, CLI tools, and off-chain clients decoding errors by numeric discriminant must update their mappings to the new codes (see `docs/error-codes-wire.md` for the full old → new table).

### Added

- **Two-step admin transfer** (`credence_delegation`): Added a pending-admin proposal and acceptance flow, cancellation, pending-admin view, and `Governable` interface implementation. Documented the API and pinned the new storage key fingerprint (closes #1910).
- **Dispute resolution views**: Expose arbitration bindings and the total dispute count through read-only entrypoints that refresh the existing TTLs (#1937).
- **Arbitration vote data moved out of instance storage** (`credence_arbitration`): per-dispute and per-voter keys — `DisputeVotes(id)`, `VoterCounter(id)`, `DisputeVoters(id)`, `VoterCasted(id, addr)`, `RoundOneVoter(id, addr)`, and `ActiveDispute(addr)` — now live in persistent storage with the workspace TTL window extended at half-life on every read and write, keeping the instance entry (loaded on every invocation) flat as votes accumulate and preventing it from reaching the entry size limit. Reads fall back to legacy instance-stored copies so pre-migration disputes still tally, count quorum, exclude round-one voters, and enforce the active-dispute guard; writes migrate the data and drop the instance copy. `cancel_dispute`, `archive_dispute`, and `reopen_dispute` clear the vote-scoped keys from both stores so terminal disputes leave no per-voter residue. `DataKey` variant order and encoding are untouched (the fingerprint test passes unchanged), the cost baseline was re-measured for the persistent-entry footprint, and `test_vote_storage.rs` pins instance-storage flatness across many votes plus the legacy migration paths (closes #1941).

- **Shared ledger and Stellar Asset test fixtures**: Added timestamp, ledger-sequence, and Stellar Asset registration helpers to `testutils`; migrated `fixed_duration_bond` tests to the shared fixtures (closes #1914).
- **Multisig signature revocation**: Signers can withdraw their approval from pending, unexpired proposals; the signature count and execution threshold reflect revocations. Added a typed missing-signature error and lifecycle tests (closes #1951).
- **Bounded bond liquidation scans** (`credence_bond`): Exposed keeper pagination over registered bond holders with generation-checked cursors, lifecycle registry maintenance, and scan-budget coverage (closes #1925).
- **DataKey fingerprint snapshots**: Added pinned XDR fingerprints for every `DataKey` variant in `credence_registry`, `credence_treasury`, `timelock`, `credence_multisig`, `fixed_duration_bond`, and `bounty-escrow` so storage-key changes cannot silently orphan ledger entries (closes #1758).
- **Dispute-resolution event schema tests**: Pin the topic order and data types for `created`, `resolved`, and `closed`, and verify failed transitions emit no events (closes #1746).
- **Dispute-resolution pause controls**: Added admin-configured pause administration with signer-threshold proposals; `create_dispute`, `resolve`, and `close` now reject writes while paused, while reads remain available (closes #1747).
- **Appeal round for arbitration disputes** (`credence_arbitration`): parties may now appeal a `Resolved`, `Tied`, or `NoQuorum` outcome within an admin-configurable window (default 86 400 s). `appeal_dispute(creator, id, duration)` transitions the dispute to `Appealed`, resets voting state, records round-one voters (who are excluded from round two), and opens a fresh voting window. Round two resolves under a stricter quorum set via `set_appeal_config`; the second-round outcome is final and cannot be appealed again. New status `NoQuorum` (discriminant 7) is set by `no_quorum_resolve` when voting ends without reaching quorum; `Appealed` (discriminant 8) is the non-terminal round-two state. New errors appended: `AppealWindowClosed = 24`, `AlreadyAppealed = 25`, `NotAppealable = 21`, `NotAParty = 22`, `ArbitratorVotedInRoundOne = 23`. New storage keys: `AppealWindow`, `AppealMinTotalWeight`, `AppealMinVoters`, `ResolvedAt(id)`, `AppealCount(id)`, `RoundOneVoter(id, addr)`. Covered by `test_appeal.rs`; `test_dispute_guard.rs` updated for the two new variants. Documented in `docs/arbitration.md`. (Closes #1775.)

- **Timelock delay boundaries**: Pin minimum delay acceptance/rejection for both queue entrypoints, exact too-short errors, and readiness at ETA (#1724).
- **Ownership transfer failure boundaries**: Added deterministic coverage for suspended-candidate expiry and configuration-epoch overflow, asserting rejected proposals preserve ownership state, proposal metadata, epoch, and events (closes #1422).
- **Admin configuration epoch**: Added a monotonic `ConfigEpoch` to the Admin contract that advances exactly once per committed privileged mutation (admin role changes, suspension, ownership transfer, pause configuration, pause state transitions, and pause-proposal approvals). Exposes `get_config_epoch()` so clients can detect concurrent conflicts and retry; rejected, stale, repeated, and failed operations never advance the epoch and leave no partial state. Documented in `docs/CONFIG_EPOCH.md` and covered by `test_concurrency_race_safety.rs` (closes #1297).
- **Lease scope guard** (`require_matching_lease_scope`): defence-in-depth check that a lease's scope bitmask covers the requested operation. Adds `Lease` / `lease_op` primitives and typed `LeaseScopeMismatch` / `LeaseExpired` errors in `credence_errors` (Closes #847).
- **Expired-lease guard tests**: lock Fresh / Expiring soon / Expired behaviour for `require_no_expired_lease` (Closes #845).
- **Timelock Timeout Test**: Added explicit timeout regression coverage for time-locked operation execution after the grace period (`timelock`).
- **Pause Signer Invariant**: Added invariant test for PauseSignerCount to prevent drift (`credence_delegation`).
- **Slash Bond Core**: Implemented admin-only `slash_bond` functionality with partial/full slashing and event emission.
- **Treasury Guardrails**: Added comprehensive tests and functionality for liquidity floor and slippage protection mechanisms in treasury withdrawals (`credence_treasury`).
- **Batch Bond Atomicity**: Enhanced batch operations with explicit empty batch handling and `MAX_BATCH_BOND_SIZE` enforcement (`credence_bond`).
- **Lease-Signature Helper Tests**: Added Valid / Corrupted / Revoked scenario coverage for the `verify_delegated_signature` lease-signature helper in `contracts/credence_delegation/src/test_lease_signature.rs` (closes #854).
- **Registry idempotency tests**: Added comprehensive test coverage for repeated registration attempts in `credence_registry`, verifying no duplicate records or unexpected state mutations on duplicate `register` calls (closes #1049).
- **Delegation nonce future-window guard**: Added `MAX_NONCE_FUTURE_WINDOW` defence-in-depth check to `consume_nonce` that rejects nonces more than 1 000 ahead of the current value, preventing a compromised client from jumping the nonce stream by large amounts (closes #1062).
- **CI linting guide**: Documented all maintainer-expected linter commands in `docs/CI.md` for contract contributors before PR review (closes #1064).
- **Gas benchmark notes**: Documented hot-path contract call gas profiles, benchmark methodology, and optimization patterns in `docs/gas-benchmark-notes.md` (closes #1057).

### Fixed

- **Relayed delegation signature verification** (`credence_delegation`): Bind Secp256r1 and MLDSA44 signatures to a canonical XDR/SHA-256 digest of the relayed action, reject empty signatures, and preserve Ed25519 Soroban authorization (closes #1920).
- **Registry bond code hash validation and pause gate** (`credence_registry`): `set_bond_code_hash` now rejects any hash whose length is not exactly 32 bytes at write time — under-length (including empty) input fails with `InvalidStringifiedBytes` (#230) and over-length input with `BytesTooLarge` (#239) — so a malformed reference can no longer be pinned and surface only later as `ContractCodeVerificationFailed` on every `register_trustless` call. `set_bond_code_hash` is now pause-gated like every other admin mutator, and it, `get_bond_code_hash` and `register_trustless` all extend the instance TTL. Tests pin the 0/31/32/33-byte boundaries, the paused-rejection path, and that rejected writes leave the stored hash unchanged (closes #1945).

- **Credence bond claim errors**: Replaced bare claim panics with typed contract errors, reusing `AmountMustBePositive` and appending wire-stable claim error codes 240–244. Added typed-error regression coverage and updated the error catalogue (closes #1700).
- **Arbitration cancellation validation**: Check whether the dispute can transition to `Cancelled` before applying creator-only vote-count and deadline restrictions. Terminal disputes now return `InvalidTransition`; creator attempts to cancel an active voting dispute after a vote or deadline still return `CancelNotAllowed`. Fixed the arbitration archive/reopen tests to use their fixture principals, assert successful `try_` calls fully, and verify the admin cancellation event role.

- **Typed bond entrypoint errors**: Replaced bare panics for duplicate batch attestations, withdrawal timing, liquidation eligibility, same-ledger cooldown blocking, and batch-transfer validation with typed contract errors; documented the new wire-stable codes and removed the corresponding panic-baseline entries (closes #1712).
- **Admin compilation**: Moved the private pause configuration type out of the contract implementation, removed a duplicate address validator, restored the encoded admin epoch tests as Rust source, and repaired test API usage. Routed pause execution tracing through SDK debug logs to preserve the governance-event schema and avoid invalid diagnostic symbols, and preserved the overflow error for the maximum proposal ID. Added a generated-client regression covering all seven pause entry points (closes #1602).

- **Arbitration `Archived` status had no verdict**: `require_dispute_resolved` matched only `Open | Voting | Resolving` and `Resolved | Cancelled | Tied`, so after `Archived` was added the crate did not compile (`error[E0004]: non-exhaustive patterns: &DisputeStatus::Archived not covered`). `Archived` now returns `Err(DisputeActive)`, matching the semantics `contracts/arbitration/src/status.rs` already asserted in `archived_state_is_not_terminal_for_resolution`: an archived dispute is *inactive* for lease work but is not a ruling, because `reopen_dispute` can put it back into voting. `test_dispute_guard.rs` was never declared in `lib.rs`, so its assertions never ran; it is now registered and extended with 17 relational and ledger-level regression cases (guard/predicate complementarity, the deliberate `Archived` divergence, pinned discriminants and error code, storage round-trips, out-of-range status codes, and a transition path that may clear the guard exactly once). (Closes #1454.)

- **Arbitration dispute guard**: Added a typed `ArbitrationError::OngoingDispute` guard to reject new disputes while a creator already has an unresolved dispute in progress, closing a defense-in-depth re-entry gap in the arbitration lifecycle. (Closes #850.)

- **No-dynamic-strings in production contract code** (closes #713). New workspace `clippy.toml` declares `disallowed-macros` for `format`, `format_args`, `write`, `writeln` (and their `std::` / `alloc::` / `core::` qualified forms); every contract crate now denies `clippy::disallowed_macros` under `cfg_attr(not(any(test, feature = "testutils")), ...)` so the lint fires for `cargo build --release` and the WASM build but stays silent during `cargo test` and `cargo build --features testutils`. Production contract code now requires `soroban_sdk::Symbol::new(&e, "fixed")` for on-chain event topics and revert surfaces; see `docs/no-dynamic-strings.md` for the threat model and migration table. (Closes #713.)

- Tighten storage TTL bumps across all contracts to prevent silent archival of hot-path data (closes #570). Adds `bump_instance_ttl` to every public entrypoint in `credence_registry`, `admin`, `credence_treasury`, `arbitration`, `credence_multisig`, `timelock`, and `credence_delegation`; adds `extend_ttl` after every persistent write (and on reads) in `credence_bond` slash history, emergency audit trail, and claims modules.

- **`credence_errors` discriminant & match coverage**: Resolved a build-breaking duplicate discriminant between `NoPendingAdmin = 118` and the recently-added `TimestampInFuture = 118`. `TimestampInFuture` was moved into the Delegation error block (new code `513`) and the `ErrorCategory::category()` and `ErrorExt::is_recoverable()` match arms were updated accordingly. The wire-stability assertion in `tests/error_codes_wire.rs` was bumped from `118` to `513`. These changes are safe because no contract could have been deployed with the broken `118` value (the workspace did not compile prior to this fix).

- **Missing `require_contract_uninitialized` helper**: Added `pub fn require_contract_uninitialized(e: &Env, already_initialized: bool)` to `credence_errors` so the 8 call sites in `timelock`, `credence_delegation`, `credence_bond`, `admin`, `credence_registry`, `credence_treasury`, `credence_multisig`, and `templates` that reference it via `credence_errors::require_contract_uninitialized` resolve. The helper is the reference implementation tested by `credence_errors::test_errors`.

- **`verify_no_future_ledger` invocation in `domain.rs:249`**: Replaced the function-style call (which the macro form requires `Result`-returning contexts to satisfy) with an inline `panic_with_error!` so `check_payload_age` continues to use its existing panic-based guard.

- **`DelegatedActionPayload` missing `signature_domain` field**: Added the required `signature_domain: String::from_str(&e, "CredenceDelegation")` to the initializers in `contracts/credence_delegation/src/test_payload_staleness.rs` and `contracts/credence_delegation/tests/nonce_replay.rs` so they match the post-#906 struct layout.

- **`credence_bond` duplicate declarations**: Removed duplicate `mod storage;`, `mod idempotency;` declarations and 8 duplicate `DataKey` variants (`Paused`, `PauseSigner`, `PauseSignerCount`, `PauseThreshold`, `PauseProposalCounter`, `PauseApproval`, `PauseApprovalCount`, `PauseProposal`). The new `IdempotencyKey(Bytes)` and `BorrowFrozen` variants are kept.

### Changed

- **SafeERC20 Migration**: Replaced direct `TokenClient` calls with safe wrapper functions to support non-compliant ERC20 tokens across the protocol.
- **Protocol Fixes**: Resolved compilation errors, completed `top_up` and `extend_duration` with overflow protection.
- **Event Indexing**: Migrated lifecycle events to V2 for optimized off-chain indexing.

### Removed

- **Superseded ignored batch tests**: Removed `test_atomic_failure_on_second_bond` and `test_atomic_failure_validation_order` from `contracts/credence_bond/src/test_batch.rs` (already replaced by Section J `try_*` atomicity tests) and marked `docs/known-simplifications.md` § 5.1 as resolved.

<!-- a -->
