# Dispute Resolution

This document describes the dispute lifecycle and emergency pause controls for the `dispute_resolution` contract.

## Dispute Lifecycle

```
Open → Resolved → Closed
  └─────────────→ Closed
```

Valid state transitions:

| From     | To       | Trigger   | Authorisation |
| -------- | -------- | --------- | ------------- |
| Open     | Resolved | `resolve` | resolver only for plain disputes; permissionless (any caller) once the bound arbitration ruling is final |
| Open     | Closed   | `close`   | resolver only |
| Resolved | Closed   | `close`   | resolver only |

## Closure Invariants

- **No double‑close**  
  Calling `close` on a dispute already in `Closed` state reverts with `AlreadyClosed`.

- **No unauthorised close**  
  Only the designated `resolver` (set at dispute creation) may call `close`. Any other account triggers `Unauthorized`.

- **Deterministic terminal state**  
  Once a dispute is `Closed`, no further lifecycle transitions are allowed. `resolve` and `close` return `AlreadyClosed` for invalid transitions.

## Functions

| Function | Parameters | Description |
| -------- | ---------- | ----------- |
| `initialize` | `admin: Address` | Initializes the pause administrator and state; callable once. |
| `create_dispute` | `creator, resolver: Address` → `u64` | Creates an open dispute; the creator authorizes the call. |
| `get_dispute` | `id: u64` → `Result<Dispute, DisputeError>` | Returns the dispute details. |
| `get_arbitration_binding` | `id: u64` -> `Option<ArbitrationBinding>` | Returns the arbitration contract and arbitration dispute ID, or `None` for plain/unknown disputes. Refreshes instance and existing binding TTLs. |
| `get_dispute_count` | `()` -> `u64` | Returns total disputes created by either path, initially zero. Closing a dispute does not reduce the count. Refreshes instance TTL. |
| `resolve` | `caller: Address, id: u64` → `Result<(), DisputeError>` | Marks an open dispute as resolved. |
| `close` | `caller: Address, id: u64` → `Result<(), DisputeError>` | Closes an open or resolved dispute. |
| `pause` / `unpause` | `caller: Address` → `Option<u64>` | Pauses immediately as admin at threshold zero, or returns a proposal ID. |
| `is_paused` | — → `bool` | Returns whether lifecycle writes are paused. |
| `set_pause_signer` | `admin, signer: Address, enabled: bool` | Adds or removes an authorized pause signer. |
| `set_pause_threshold` | `admin, threshold: u32` | Sets the signer approval threshold. |
| `approve_pause_proposal` | `signer, proposal_id: u64` | Adds a signer approval to a pause proposal. |
| `execute_pause_proposal` | `proposal_id: u64` | Executes a proposal once its approval threshold is met. |

## Errors

| Error | Code | Description |
| ----- | ---- | ----------- |
| `DisputeNotFound` | 1 | The given dispute ID does not exist. |
| `AlreadyClosed` | 2 | Invalid transition from a closed or resolved state. |
| `Unauthorized` | 3 | Caller is not the authorized resolver of a plain dispute. |
| `Paused` | 4 | State-changing dispute operation rejected while paused. |
| `ArbitrationNotResolved` | 5 | Bound arbitration dispute has no final `Resolved` ruling. |
| `ArbitrationTied` | 6 | Bound arbitration dispute ended in a tie. |
| `ArbitrationNoQuorum` | 7 | Bound arbitration dispute ended without meeting quorum. |
| `ArbitrationDisputeNotFound` | 8 | Arbitration dispute does not exist in the given contract. |
| `ArbitrationCreatorMismatch` | 9 | Dispute creator is not the arbitration dispute's creator. |
| `ArbitrationAlreadyBound` | 10 | The `(arbitration_contract, arbitration_dispute_id)` pair is already bound. |
| `IdOverflow` | 11 | The dispute ID counter would overflow past `u64::MAX`. |
| `IdCollision` | 12 | The next dispute ID already has a dispute stored under it. |
| `CursorOutOfRange` | 13 | Pagination cursor is greater than or equal to the indexed dispute count. |

Pause administration errors use the shared `credence_errors::ContractError`
catalogue, including `AlreadyInitialized`, `NotInitialized`, `NotAdmin`,
`NotSigner`, `ThresholdExceedsSigners`, `ProposalNotFound`, and
`InsufficientApprovals`.

## Events

| Event | Topics | Data | Trigger |
| ----- | ------ | ---- | ------- |
| `created` | `("created", id)` | `(creator, resolver)` | `create_dispute` |
| `resolved` | `("resolved", id)` | `(creator, caller)` | `resolve` |
| `closed` | `("closed", id)` | `(creator, caller)` | `close` |
| `pause_proposed` | `("pause_proposed", id)` | action code | `pause` / `unpause` |
| `pause_approved` | `("pause_approved", id)` | signer | `approve_pause_proposal` |
| `paused` / `unpaused` | corresponding event topic | proposal ID and pause reason, where applicable | pause execution |
| `pause_signer_set` / `pause_threshold_set` | corresponding event topic | updated configuration | admin configuration |

## Authorisation

- The `resolver` address is immutable and set at creation.
- For plain disputes (no arbitration binding), only the resolver can call `resolve` and `close`.
- For arbitration-backed disputes, `resolve` is permissionless once the bound arbitration ruling is final (see below); `close` remains resolver-only.
- `initialize(admin)` sets the administrator for pause controls.
- The administrator manages pause signers and the approval threshold.
- When the threshold is zero, only the admin can pause or unpause directly.
- When the threshold is non-zero, registered signers propose and approve pause or unpause.

## Emergency Pause

The pause guard rejects `create_dispute`, `resolve`, and `close` with
`DisputeError::Paused`. Read operations, including `get_dispute` and
`is_paused`, remain available. Pause proposals can still be approved and
executed while paused so the contract can be unpaused.

## Storage TTL

Dispute records must stay live while a bound arbitration ruling is pending, so
the TTL windows match the `arbitration` and `credence_registry` contracts
(at a 5 s ledger cadence):

| Storage | Threshold | Extend to | Approx. window |
| ------- | --------- | --------- | -------------- |
| Persistent (`Dispute(id)`, `ArbitrationBinding(id)`, `ArbitrationBound`) | `PERSISTENT_TTL_THRESHOLD` = 1_555_200 | `PERSISTENT_TTL_EXTEND_TO` = 3_110_400 | ~180 days |
| Instance | `INSTANCE_TTL_THRESHOLD` = 15_768_000 | `INSTANCE_TTL_EXTEND_TO` = 31_536_000 | ~1 year (clamped by the host to the ledger's `max_entry_ttl`) |

The persistent threshold is half of the extend-to value. It applies to:

- `bump_instance_ttl` — the instance entry, on every entry point that touches
  the dispute counter, pause state, or lifecycle.
- `bump_persistent_ttl` — `Dispute(id)` and `ArbitrationBound` entries after a
  write.
- `get_binding` — `ArbitrationBinding(id)`, refreshed when a binding is read.

`get_dispute` refreshes the instance TTL and the `Dispute(id)` entry.
`get_arbitration_binding` refreshes the instance TTL and any existing
`ArbitrationBinding(id)`. As a result, a dispute survives well past the old 3,600-ledger (~5 h) window;
`tests/test.rs::test_dispute_survives_past_old_ttl_window` covers this.

## Security & Determinism

- `Closed` is terminal; paused write attempts do not change dispute records.
- `get_dispute` and `is_paused` remain available during an emergency pause.

## Tests

Pause behavior is covered in `contracts/dispute_resolution/tests/test_pausable.rs`.
Quorum tests are in:

- `contracts/arbitration/src/test.rs` — basic config + single-voter edge case
- `contracts/arbitration/src/test_lifecycle.rs` — lifecycle integration tests for all quorum branches

## Arbitration-backed resolution (`dispute_resolution`)

A `dispute_resolution` dispute can delegate its ruling to a `credence_arbitration`
contract instead of a single resolver address. The two contracts are connected via
a binding record, so a dispute is resolved from an on-chain weighted vote with no
off-chain glue.

### Binding

`create_arbitration_dispute(creator, arbitration_contract, arbitration_dispute_id)`
creates a dispute whose `resolver` is `arbitration_contract` and writes an
`ArbitrationBinding { arbitration_contract, arbitration_dispute_id }` at
`DataKey::ArbitrationBinding(id)`. The binding is the sole thing that makes
`resolve` require a verified ruling.

Creation validates the target arbitration dispute on-chain through
`ArbitrationClient::get_dispute` before writing anything:

- the arbitration dispute must exist in `arbitration_contract`, otherwise the
  call fails with `ArbitrationDisputeNotFound` (8);
- `creator` must equal the arbitration dispute's `creator`, otherwise the call
  fails with `ArbitrationCreatorMismatch` (9);
- each `(arbitration_contract, arbitration_dispute_id)` pair can be bound only
  once, enforced by the reverse index `DataKey::ArbitrationBound(Address, u64)`;
  a duplicate bind fails with `ArbitrationAlreadyBound` (10).

### Verified resolution (permissionless)

When a binding exists, `resolve(caller, id)` is **permissionless**: any address
may finalize the dispute once the arbitration ruling is final. The outcome is
read from the bound arbitration contract through the cross-contract client
(`interfaces::arbitration::ArbitrationClient`) and verified by
`verify_ruling`; the caller's identity is never used as the outcome or as an
authorization gate. The caller is not required to authorize the call, and the
arbitration contract does **not** need to sign or call back into this contract
(previously `resolve` required `caller == arbitration_contract`, which no real
caller could satisfy outside tests using `mock_all_auths`). Plain disputes keep
the original resolver-only, authenticated behaviour. The resolved event still
records the actual `caller`.

The applied ruling is mapped as follows:

| Arbitration status | Outcome               | `dispute_resolution` result          |
| ------------------ | --------------------- | ------------------------------------ |
| `Resolved`         | non-zero (a winner)   | dispute → `Resolved`                 |
| `Resolved`         | `0` (inconsistent)    | `DisputeError::ArbitrationNotResolved` (5) |
| `Tied`             | `0`                   | `DisputeError::ArbitrationTied` (6)   |
| `NoQuorum`         | `0`                   | `DisputeError::ArbitrationNoQuorum` (7) |
| anything else      | –                     | `DisputeError::ArbitrationNotResolved` (5) |

A rejected ruling leaves the dispute `Open`, so the same call can be retried once
the arbitration dispute reaches a final ruling. A dispute with no binding keeps
the original behaviour exactly: its plain address resolver resolves it as before.

### Events

| Event       | Topics                       | Data                                                  | Trigger                        |
| ----------- | ---------------------------- | ----------------------------------------------------- | ------------------------------ |
| `arb_bound` | `("arb_bound", id)`          | `(arbitration_contract, arbitration_dispute_id)`      | `create_arbitration_dispute`   |
| `arb_res`   | `("arb_res", id)`            | `(arbitration_dispute_id, outcome)`                   | arbitration-backed `resolve`   |

### Errors

| Error                       | Code | Description                                                        |
| --------------------------- | ---- | ------------------------------------------------------------------ |
| `ArbitrationNotResolved`    | 5    | Bound arbitration dispute has no final `Resolved` ruling.          |
| `ArbitrationTied`           | 6    | Bound arbitration dispute ended in a tie.                          |
| `ArbitrationNoQuorum`       | 7    | Bound arbitration dispute ended without meeting quorum.            |
| `ArbitrationDisputeNotFound`| 8    | Arbitration dispute does not exist in the given contract.          |
| `ArbitrationCreatorMismatch`| 9    | Dispute creator is not the arbitration dispute's creator.          |
| `ArbitrationAlreadyBound`   | 10   | The `(arbitration_contract, arbitration_dispute_id)` pair is bound. |
| `IdOverflow` | 11 | The dispute ID counter would overflow past `u64::MAX`. |
| `IdCollision` | 12 | The next dispute ID already has a dispute stored under it. |
| `CursorOutOfRange` | 13 | Pagination cursor is greater than or equal to the indexed dispute count. |

