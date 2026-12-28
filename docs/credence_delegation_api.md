# CredenceDelegation API Reference

The **CredenceDelegation** contract manages the relationships between account owners and their authorized delegates. It is designed to handle temporary permissions for identity management and the tracking of attestation statuses within the ecosystem.



## 🏗 Data Structures

### `Delegation`
The core object representing a permission grant.
| Field | Type | Description |
| :--- | :--- | :--- |
| `owner` | `Address` | The account granting the permission. |
| `delegate` | `Address` | The account receiving the permission. |
| `delegation_type` | `DelegationType` | The scope of the grant (Attestation or Management). |
| `expires_at` | `u64` | Ledger timestamp when the permission automatically expires. Must be in the bounded lifetime window. |
| `revoked` | `bool` | Manual override flag to cancel permission before expiry. |
| `revoked_at` | `u64` | Ledger timestamp when revocation occurred; `0` while not revoked. |
| `scheme` | `u32` | Signature scheme recorded at creation (`0` = Ed25519, `1` = Secp256r1, `2` = MLDSA44). |

### `LegacyDelegation`
Pre-v2 on-disk layout (`owner`, `delegate`, `delegation_type`, `expires_at`,
`revoked`) used only for lazy migration on read. `load_delegation` upgrades a
legacy entry on first read by filling `revoked_at = 0` and `scheme = 0`, then
re-saves it in the current `Delegation` layout.

### `DelegationType` (Enum)
* **`Attestation`**: Permission to vouch for identity claims.
* **`Management`**: Permission to perform administrative actions on behalf of the owner.

### `AttestationStatus` (Enum)
Used for checking the health of an attestation:
* **`Active`**: Found and currently valid.
* **`InGrace`**: Expired, but still within the revocation grace window. This is audit state only and does not restore authority.
* **`Expired`**: Expired beyond the grace window.
* **`Revoked`**: Found but manually cancelled.
* **`NotFound`**: No record exists.

### `DelegationStatus` (Enum)
The lifecycle state returned by `get_delegation_summary`:
* **`Active`**: `revoked == false` and `now < expires_at`.
* **`InGrace`**: Expired but within `revocation_grace_period`. It does not make the delegation valid.
* **`Expired`**: Expired outside the grace window.
* **`Revoked`**: The owner has revoked the record.

### `DelegationSummary`
The aggregated, read-only view returned by `get_delegation_summary`.
| Field | Type | Description |
| :--- | :--- | :--- |
| `is_valid` | `bool` | `true` only when not revoked and `now < expires_at`. |
| `status` | `DelegationStatus` | Current lifecycle state. |
| `time_to_expiry` | `u64` | Saturating seconds from the ledger timestamp to `expires_at`; `0` at or after expiry. |
| `delegation_type` | `DelegationType` | Attestation or Management scope. |
| `revoked_at` | `u64` | Ledger timestamp of revocation; `0` when not revoked. |
| `scheme` | `u32` | Stored signature scheme metadata; the API currently reports Ed25519 (`0`) for legacy-compatible summaries. |

### `DelegatedActionPayload`
The domain-separated, off-chain signed payload accepted by delegated entrypoints.
| Field | Type | Description |
| :--- | :--- | :--- |
| `domain` | `DomainTag` | `Delegate`, `RevokeDelegation`, or `RevokeAttestation`. |
| `owner` | `Address` | Authority that signed the action. |
| `target` | `Address` | Delegate or subject; must match the call argument. |
| `contract_id` | `Address` | Must equal `e.current_contract_address()`. |
| `nonce` | `u64` | Owner nonce captured from `get_nonce(owner)`. |
| `scheme` | `u32` | `0` Ed25519, `1` Secp256r1, `2` MLDSA44. |
| `ledger_number` | `u32` | Ledger sequence at signing time. |
| `signature_domain` | `String` | Deployment-neutral domain label; must match `CredenceDelegation`. |

The payload is fresh only when `ledger_number` is not ahead of the current ledger and
`current_sequence - ledger_number <= MAX_PAYLOAD_AGE_LEDGERS` (`200` ledgers).

### `PauseProposalView`
The aggregated read-only view returned by `get_pause_proposal_state`.
| Field | Type | Description |
| :--- | :--- | :--- |
| `proposal_id` | `u64` | Proposal identifier queried. |
| `action` | `u32` | `1` for Pause, `2` for Unpause, `0` for no live payload. |
| `approvals` | `u32` | Distinct approval count. |
| `approved_by` | `Vec<Address>` | Approvers found among the caller-supplied candidate `signers`. |
| `executed` | `bool` | Whether the view detects that the proposal was executed. |

---

## Initialization

### `initialize(e: Env, admin: Address)`
Sets the contract administrator. 
* **Guard**: Panics with `"already initialized"` if called more than once.

## Admin Transfer

Admin rotation uses a two-step proposal and acceptance flow:

- `propose_admin(current_admin, new_admin)` requires the current admin's
  authorization and records a pending candidate. The current admin remains
  active until acceptance.
- `accept_admin(new_admin)` requires authorization from the pending address,
  transfers administration, and clears the pending proposal.
- `cancel_admin_proposal(current_admin)` lets the current admin cancel an
  outstanding proposal.
- `get_admin()` and `get_pending_admin()` expose the active and pending
  addresses.

The contract implements `interfaces::governable::Governable`. Its
`set_admin(new_admin)` method creates a proposal; it does not transfer
administration immediately.

---

## Delegation Workflows

### `delegate(...)`
Creates a new delegation record.
* **Parameters**: `owner`, `delegate`, `delegation_type`, `expires_at`.
* **Authorization**: `owner.require_auth()`.
* **Validation**: `expires_at` must be greater than the current ledger timestamp and no later than `now + MAX_DELEGATION_DURATION` (`365 days` by default).
* **Logic**: Overwrites any existing delegation of the same type.

### `execute_delegated_delegate(...)`
Creates a delegation through a relayed, domain-separated payload.
* **Parameters**: `owner`, `delegate`, `delegation_type`, `expires_at`, `payload`, `signature: Bytes`.
* **Authorization**: A `DomainTag::Delegate` payload bound to the current contract address; Ed25519 also requires `owner.require_auth()`, while Secp256r1 and MLDSA44 require a valid registered-verifier signature.
* **Validation**: Applies the same expiry bounds as `delegate(...)` before nonce consumption, so an invalid over-long expiry cannot burn the owner's nonce.
* **Non-Ed25519**: Verifies the canonical digest and the separate `signature` argument with the registered scheme verifier.

### `revoke_delegation(...)`
Cancels a generic delegation.
* **Parameters**: `owner`, `delegate`, `delegation_type`, `nonce`.
* **Authorization**: Only the `owner` can revoke.
* **Logic**: Sets `revoked` to `true`.

### `revoke_attestation(...)`
A specific helper function to revoke permissions specifically of the `Attestation` type.
* **Parameters**: `attester` (the owner), `subject` (the delegate), `nonce`.
* **Authorization**: `attester.require_auth()`.

### `cleanup_expired(...)`
Permissionlessly removes an expired delegation record from storage to reclaim rent.
* **Parameters**: `owner`, `delegate`, `delegation_type`.
* **Authorization**: None (permissionless).
* **Grace Window Protection**: When `revocation_grace_period > 0` (default `300` seconds), unrevoked delegations cannot be cleaned while `now <= expires_at + revocation_grace_period` (`InGrace`). Cleanup rejects with `ContractError::DelegationNotExpired` until `now > expires_at + revocation_grace_period`, preserving `InGrace` status views and the owner's late-revocation window. When `revocation_grace_period == 0`, or when the delegation is already revoked, cleanup succeeds as soon as `now >= expires_at`.

---

## Validation & View Functions



### `is_valid_delegate(...)`
The primary check for other contracts to use.
* **Logic**: Returns `true` only if the record exists, `revoked` is false, and the current ledger timestamp is strictly less than `expires_at`. At `timestamp == expires_at`, the delegation is expired and invalid.

### `get_attestation_status(...)`
A high-level check for the state of a specific attestation.
* **Returns**: `Active`, `Revoked`, or `NotFound`.

### `get_delegation(...)`
**Signature**: `pub fn get_delegation(e: Env, owner: Address, delegate: Address, delegation_type: DelegationType) -> Delegation`
Returns the raw `Delegation` struct. Panics if no record is found. Pre-v2
entries are transparently upgraded in place on first read.

### `get_delegation_summary(...)`
**Signature**: `pub fn get_delegation_summary(e: Env, owner: Address, delegate: Address, delegation_type: DelegationType) -> DelegationSummary`
Returns an aggregated view including `revoked_at` and the persisted `scheme`.
For legacy entries, `scheme` reads as `0` (Ed25519) after lazy migration.

### `get_delegation_count(e: Env, owner: Address) -> u32`
Returns the number of delegation records currently indexed for `owner`
(including revoked records that have not yet been cleaned up).

### `get_delegations_by_owner(e: Env, owner: Address, start: u32, limit: u32) -> Vec<DelegationSummaryEntry>`
Returns a page of an owner's delegations together with their current
[`DelegationSummary`](delegation-summary-view.md) state. The per-owner index is
kept dense using swap-and-pop removal in `cleanup_expired` and updated on
delegation creation only for new `(delegate, delegation_type)` keys.

* `start` — zero-based index into the owner's list; panics with
  `ContractError::CursorOutOfRange` when `start >= get_delegation_count(owner)`.
* `limit` — maximum number of entries to return; capped at
  `MAX_DELEGATIONS_PAGE_LIMIT` (`50`). `limit == 0` returns an empty vector.

### `DelegationSummaryEntry`
| Field | Type | Description |
| :--- | :--- | :--- |
| `delegate` | `Address` | The delegate for this entry. |
| `delegation_type` | `DelegationType` | The delegation scope (`Attestation` or `Management`). |
| `summary` | `DelegationSummary` | Aggregated validity/lifecycle view for the delegation. |

### Per-owner cap
An owner may hold at most `MAX_DELEGATIONS_PER_OWNER` (`256`) delegations.
Creating one beyond the cap panics with `ContractError::StorageCapReached`.
Re-delegating an existing `(delegate, delegation_type)` pair (including after
revocation) reuses the existing index slot and does not create a duplicate.

---

## Security & Error Reference

| Panic Message | Cause |
| :--- | :--- |
| `already initialized` | Attempted to re-run the `initialize` function. |
| `expiry must be in the future` | The `expires_at` provided is $\le$ current ledger timestamp. |
| `delegation expiry exceeds maximum duration` | The `expires_at` provided is greater than `now + MAX_DELEGATION_DURATION`. |
| `delegation not found` | Attempted to get or revoke a non-existent record. |
| `already revoked` | Attempted to revoke a delegation that is already in a revoked state. |
| `StorageCapReached` (#224) | Attempted to create more than `MAX_DELEGATIONS_PER_OWNER` delegations for one owner. |
| `CursorOutOfRange` (#226) | `get_delegations_by_owner` called with `start >= get_delegation_count(owner)`. |

## Expiry Security Notes

`MAX_DELEGATION_DURATION` is currently `365 days`. This rejects unbounded
delegations such as `u64::MAX` while preserving normal short-lived delegation
flows. Expired delegations are invalid even if they have not been manually
revoked, and an owner may still revoke an expired record to preserve explicit
audit state.

## Grace Period

`set_revocation_grace_period(admin, grace_seconds)` configures the post-expiry
window during which a delegation reports `InGrace` status and late revocation
is still permitted.

| Constant | Value | Notes |
| :--- | :--- | :--- |
| `DEFAULT_REVOCATION_GRACE_PERIOD` | 300 s (5 min) | Used when no value has been stored. |
| `MAX_REVOCATION_GRACE_PERIOD` | 604 800 s (7 days) | Hard upper bound enforced by the setter. |

Values above `MAX_REVOCATION_GRACE_PERIOD` are rejected with
`ContractError::ParameterOutOfBounds` (code **516**). This prevents an
unbounded window from keeping every expired delegation in `InGrace` status
indefinitely (e.g. `u64::MAX` would saturate `expires_at + grace` and cause
`InGrace` forever).

Every successful call emits a `grace_period_set` event:

```
topics : (Symbol("grace_period_set"), admin: Address)
data   : (old_grace: u64, new_grace: u64)
```

Indexers should subscribe to this event to track when the grace window changes.

---

# Complete Entrypoint Reference

The sections below cover every `pub fn` in the `CredenceDelegation` contract implementation.
**Pause gating** means whether normal mutating operations are rejected by
`ContractPaused` (`106`). Read-only functions remain usable unless explicitly noted.

### `version`

**Signature**
```rust
pub fn version(e: Env) -> String
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None.
- **Events:** None.

### `initialize`

**Signature**
```rust
pub fn initialize(e: Env, admin: Address)
```

- **Authorization:** Callable once; no existing admin authorization is required before initialization.
- **Pause gating:** None. Initializes pause state as unpaused.
- **Errors:** `AlreadyInitialized` (`2`) if an admin is already stored.
- **Events:** None.

### `delegate`

**Signature**
```rust
pub fn delegate(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
    expires_at: u64,
    nonce: u64,
) -> Delegation
```

- **Authorization:** `owner.require_auth()`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `ExpiryInPast` (`500`), `DelegationExpiryTooLong` (`503`), `InvalidNonce` (`208`), `StorageCapReached` (`224`), `Overflow` (`700`).
- **Events:** `delegation_created` with the stored `Delegation`.

### `revoke_delegation`

**Signature**
```rust
pub fn revoke_delegation(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
    nonce: u64,
)
```

- **Authorization:** `owner.require_auth()`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `InvalidNonce` (`208`), `DelegationNotFound` (`501`), `AlreadyRevoked` (`502`), `RevocationGraceExpired` (`508`).
- **Events:** `delegation_revoked` with the updated `Delegation`.

### `revoke_attestation`

**Signature**
```rust
pub fn revoke_attestation(e: Env, attester: Address, subject: Address, nonce: u64)
```

- **Authorization:** `attester.require_auth()`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `InvalidNonce` (`208`), `DelegationNotFound` (`501`), `AlreadyRevoked` (`502`), `RevocationGraceExpired` (`508`).
- **Events:** `delegation_revoked` with the updated attestation `Delegation`.

### `execute_delegated_delegate`

**Signature**
```rust
pub fn execute_delegated_delegate(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
    expires_at: u64,
    payload: DelegatedActionPayload,
) -> Delegation
```

- **Authorization:** `owner.require_auth()` plus a payload whose domain is `Delegate`, owner is `owner`, target is `delegate`, and contract ID/signature domain are valid.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `DomainMismatch` (`225`), `OwnerMismatch` (`219`), `TargetMismatch` (`220`), `ContractIdMismatch` (`221`), `TimestampInFuture` (`118`), `PayloadTooOld` (`510`), `UnknownScheme` (`504`), `VerifierNotRegistered` (`506`), `VerificationFailed` (`507`), `ExpiryInPast` (`500`), `DelegationExpiryTooLong` (`503`), `InvalidNonce` (`208`), `StorageCapReached` (`224`), `Overflow` (`700`).
- **Events:** `delegation_created` with the stored `Delegation`.

### `execute_delegated_revoke`

**Signature**
```rust
pub fn execute_delegated_revoke(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
    payload: DelegatedActionPayload,
)
```

- **Authorization:** `owner.require_auth()` plus a payload whose domain is `RevokeDelegation`, owner is `owner`, target is `delegate`, and contract ID/signature domain are valid.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `DomainMismatch` (`225`), `OwnerMismatch` (`219`), `TargetMismatch` (`220`), `ContractIdMismatch` (`221`), `TimestampInFuture` (`118`), `PayloadTooOld` (`510`), `UnknownScheme` (`504`), `VerifierNotRegistered` (`506`), `VerificationFailed` (`507`), `InvalidNonce` (`208`), `DelegationNotFound` (`501`), `AlreadyRevoked` (`502`), `RevocationGraceExpired` (`508`).
- **Events:** `delegation_revoked` with the updated `Delegation`.

### `execute_delegated_revoke_attest`

**Signature**
```rust
pub fn execute_delegated_revoke_attest(
    e: Env,
    attester: Address,
    subject: Address,
    payload: DelegatedActionPayload,
)
```

- **Authorization:** `attester.require_auth()` plus a payload whose domain is `RevokeAttestation`, owner is `attester`, target is `subject`, and contract ID/signature domain are valid.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `DomainMismatch` (`225`), `OwnerMismatch` (`219`), `TargetMismatch` (`220`), `ContractIdMismatch` (`221`), `TimestampInFuture` (`118`), `PayloadTooOld` (`510`), `UnknownScheme` (`504`), `VerifierNotRegistered` (`506`), `VerificationFailed` (`507`), `InvalidNonce` (`208`), `DelegationNotFound` (`501`), `AlreadyRevoked` (`502`), `RevocationGraceExpired` (`508`).
- **Events:** `delegation_revoked` with the updated attestation `Delegation`.

### `get_delegation_summary`

**Signature**
```rust
pub fn get_delegation_summary(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
) -> DelegationSummary
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** `DelegationNotFound` (`501`) if no record exists.
- **Events:** None.

### `get_delegation_count`

**Signature**
```rust
pub fn get_delegation_count(e: Env, owner: Address) -> u32
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None.
- **Events:** None.

### `get_delegations_by_owner`

**Signature**
```rust
pub fn get_delegations_by_owner(
    e: Env,
    owner: Address,
    start: u32,
    limit: u32,
) -> Vec<DelegationSummaryEntry>
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** `CursorOutOfRange` (`226`) when `start >= get_delegation_count(owner)`. `limit == 0` returns an empty vector.
- **Events:** None.

### `cleanup_expired`

**Signature**
```rust
pub fn cleanup_expired(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
)
```

- **Authorization:** None; permissionless.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `DelegationNotFound` (`501`), `DelegationNotExpired` (`509`) unless `now >= expires_at`.
- **Events:** `delegation_cleaned` with topics `(delegation_cleaned, owner, delegate)` and data `delegation_type`.

### `get_delegation`

**Signature**
```rust
pub fn get_delegation(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
) -> Delegation
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** `DelegationNotFound` (`501`) if no record exists.
- **Events:** None.

### `is_valid_delegate`

**Signature**
```rust
pub fn is_valid_delegate(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
) -> bool
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None; a missing record returns `false`.
- **Events:** None.

### `check_delegation_active`

**Signature**
```rust
pub fn check_delegation_active(
    e: Env,
    owner: Address,
    delegate: Address,
    delegation_type: DelegationType,
)
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** `DelegationNotFound` (`501`) for a missing record; `DelegationInactive` (`511`) if revoked or expired.
- **Events:** None.

### `get_attestation_status`

**Signature**
```rust
pub fn get_attestation_status(
    e: Env,
    attester: Address,
    subject: Address,
) -> AttestationStatus
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None; missing data returns `AttestationStatus::NotFound`.
- **Events:** None.

### `set_revocation_grace_period`

**Signature**
```rust
pub fn set_revocation_grace_period(e: Env, admin: Address, grace_seconds: u64)
```

- **Authorization:** `admin.require_auth()` and the stored admin must match `admin`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `NotAdmin` (`100`), `ParameterOutOfBounds` (`516`) if `grace_seconds > MAX_REVOCATION_GRACE_PERIOD`.
- **Events:** `grace_period_set` with topics `(grace_period_set, admin)` and data `(old_grace, new_grace)`.

### `get_revocation_grace_period`

**Signature**
```rust
pub fn get_revocation_grace_period(e: Env) -> u64
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None.
- **Events:** None.

### `get_nonce`

**Signature**
```rust
pub fn get_nonce(e: Env, identity: Address) -> u64
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None. The default missing nonce is `0`.
- **Events:** None.

### `invalidate_nonce_range`

**Signature**
```rust
pub fn invalidate_nonce_range(e: Env, identity: Address, new_nonce: u64)
```

- **Authorization:** `identity.require_auth()`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `InvalidNonce` (`208`) if `new_nonce <= current_nonce` or the requested span exceeds `MAX_NONCE_INVALIDATION_SPAN` (`10,000`); `Underflow` (`701`) is also used if checked subtraction fails.
- **Events:** `nonce_invalidated` with topics `(nonce_invalidated, identity)` and data `(from_nonce, to_nonce)`.

### `register_verifier`

**Signature**
```rust
pub fn register_verifier(e: Env, admin: Address, scheme: u32, verifier_id: Address)
```

- **Authorization:** `admin.require_auth()` and `admin` must equal the stored admin.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `NotInitialized` (`1`), `NotAdmin` (`100`), `UnknownScheme` (`504`) for an unrecognized scheme.
- **Events:** `verifier_registered` with topics `(verifier_registered, scheme)` and data `verifier_id`, plus the typed `"verifier","registered"` event with `{scheme, verifier_id, admin}`.

### `get_verifier`

**Signature**
```rust
pub fn get_verifier(e: Env, scheme: u32) -> Option<Address>
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None; unknown or unregistered schemes return `None`.
- **Events:** None.

### `pause`

**Signature**
```rust
pub fn pause(e: Env, caller: Address) -> Option<u64>
```

- **Authorization:** If the pause threshold is `0`, the stored admin must call and authenticate. If threshold-based multisig is configured, `caller` must be a registered pause signer.
- **Pause gating:** Direct admin pause is allowed when unpaused; threshold-based `pause` also starts or approves a proposal.
- **Errors:** `NotAdmin` (`100`), `NotSigner` (`104`), `InvalidPauseAction` (`107`) for an invalid stored action, `Overflow` (`700`) where approval counts overflow.
- **Events:** When threshold is `0`, `paused` with data `(None, caller_string)`. In multisig mode, `pause_proposed` for a new proposal and later `pause_approved` when the caller records approval.

### `unpause`

**Signature**
```rust
pub fn unpause(e: Env, caller: Address) -> Option<u64>
```

- **Authorization:** With threshold `0`, the stored admin must call and authenticate. With threshold-based multisig, the admin may always unpause directly; otherwise `caller` must be a registered pause signer.
- **Pause gating:** This entrypoint is the administrative recovery path used to leave the paused state.
- **Errors:** `NotInitialized` (`1`), `NotAdmin` (`100`), `NotSigner` (`104`), `InvalidPauseAction` (`107`), `Overflow` (`700`).
- **Events:** `unpaused` with proposal ID data; threshold-based proposal creation may also emit `pause_proposed`, and approval records emit `pause_approved`.

### `is_paused`

**Signature**
```rust
pub fn is_paused(e: Env) -> bool
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None.
- **Events:** None.

### `set_pause_signer`

**Signature**
```rust
pub fn set_pause_signer(e: Env, admin: Address, signer: Address, enabled: bool)
```

- **Authorization:** `admin.require_auth()` and the stored admin must match `admin`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `ContractPaused` (`106`), `NotAdmin` (`100`).
- **Events:** `pause_signer_set` with topics `(pause_signer_set, signer)` and data `enabled`.

### `set_pause_threshold`

**Signature**
```rust
pub fn set_pause_threshold(e: Env, admin: Address, threshold: u32)
```

- **Authorization:** `admin.require_auth()` and the stored admin must match `admin`.
- **Pause gating:** Rejected with `ContractPaused` (`106`) while paused.
- **Errors:** `ContractPaused` (`106`), `NotAdmin` (`100`), `ThresholdExceedsSigners` (`601`) if threshold exceeds the signer count, `InvalidPauseAction` (`107`) if threshold is `0` while signers exist.
- **Events:** `pause_threshold_set` with data `threshold`.

### `approve_pause_proposal`

**Signature**
```rust
pub fn approve_pause_proposal(e: Env, signer: Address, proposal_id: u64)
```

- **Authorization:** `signer.require_auth()` and signer must be registered.
- **Pause gating:** None; approval remains available while paused.
- **Errors:** `NotSigner` (`104`), `ProposalNotFound` (`603`), `InvalidPauseAction` (`107`), `StaleEpoch` (`513`), `Overflow` (`700`) if the approval count overflows.
- **Events:** `pause_approved` with topics `(pause_approved, proposal_id)` and data `signer`.

### `execute_pause_proposal`

**Signature**
```rust
pub fn execute_pause_proposal(e: Env, proposal_id: u64)
```

- **Authorization:** No direct signer authorization is required at execution; the stored approval threshold must already have been reached.
- **Pause gating:** None; required to execute unpause proposals while paused.
- **Errors:** `ProposalNotFound` (`603`), `InvalidPauseAction` (`107`), `StaleEpoch` (`513`), `InsufficientApprovals` (`605`).
- **Events:** `paused` for a Pause proposal or `unpaused` for an Unpause proposal; proposal payload and approval-count entries are cleared.

### `get_pause_proposal_state`

**Signature**
```rust
pub fn get_pause_proposal_state(
    e: Env,
    proposal_id: u64,
    signers: Vec<Address>,
) -> PauseProposalView
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** None.
- **Events:** None.

### `get_proposal_by_legacy_id`

**Signature**
```rust
pub fn get_proposal_by_legacy_id(e: Env, legacy_id: u64) -> u32
```

- **Authorization:** None.
- **Pause gating:** None.
- **Errors:** `ProposalNotFound` (`603`) if no proposal exists under the legacy ID.
- **Events:** None.

---

# Delegated Relayer Flow

1. Query `get_nonce(owner)` immediately before constructing the payload.
2. Set `domain` to the exact operation domain: `Delegate`, `RevokeDelegation`, or `RevokeAttestation`.
3. Set `owner` to the signer, `target` to the delegate or subject, and `contract_id` to this contract's address.
4. Set `scheme` to a supported scheme and `ledger_number` to the current ledger sequence, not a wall-clock timestamp.
5. Construct the canonical signed payload and signature using the relayer/off-chain signing implementation.
6. Submit through the matching delegated entrypoint. The contract verifies payload binding and staleness before consuming `payload.nonce`.
7. If the payload is stale or rejected by its nonce, re-query `get_nonce(owner)` and re-sign when appropriate. Never reuse a consumed nonce.

`MAX_PAYLOAD_AGE_LEDGERS` is `200`; at a 5-second Stellar ledger close target this is approximately 17 minutes. The nonce is per owner and shared across direct and relayed operations.

For replay, nonce, and recovery details, see [Nonce Model](nonce-model.md). For expected revoke replay semantics, see [Delegation Failure Modes](delegation-failure-modes.md). For integration workflows, see [Delegation Handbook](DELEGATION_HANDBOOK.md).
## Multi-Scheme Relayer Signatures

The three relayer entrypoints accept a separate `signature: Bytes` argument;
the signature is not part of `DelegatedActionPayload`. Ed25519 continues to
use Soroban authorization (`owner.require_auth()` / `attester.require_auth()`)
and ignores this argument. Secp256r1 and MLDSA44 use the separate signature
without requiring Ed25519 authorization, and receive the 32-byte digest and
signature bytes in the verifier call. An empty signature for either non-Ed25519
scheme fails with `VerificationFailed`.

The digest is `SHA-256(XDR(Vec<Val>))`, where the vector fields are encoded in
this exact order:

1. `signature_domain: String` (must be `"CredenceDelegation"`)
2. `domain_tag: u32` (`Delegate = 0`, `RevokeDelegation = 1`, `RevokeAttestation = 2`)
3. `owner: Address`
4. `target: Address`
5. `contract_id: Address`
6. `nonce: u64`
7. `scheme: u32`
8. `ledger_number: u32`
9. `delegation_type: u32` (`Attestation = 0`, `Management = 1`)
10. `expires_at: u64`, present only for `Delegate`

The delegation type is included to prevent reuse across permission scopes.
The relayer must sign the digest for the exact entrypoint arguments and submit
the signature separately. Use the current ledger sequence in `ledger_number`;
the payload must be submitted within `MAX_PAYLOAD_AGE_LEDGERS` (200 ledger
sequences). Use a fresh nonce from `get_nonce(owner)` for each request; the
nonce is consumed only after successful verification.

```rust
execute_delegated_delegate(owner, delegate, delegation_type, expires_at, payload, signature)
execute_delegated_revoke(owner, delegate, delegation_type, payload, signature)
execute_delegated_revoke_attest(attester, subject, payload, signature)
```

`CONTRACT_SPEC_VERSION` is `3` for this ABI change. A pinned digest test vector
is maintained in `domain.rs`; details and integration guidance are in
[LEASE_SIGNATURES.md](LEASE_SIGNATURES.md) and
[signature-scheme-upgrade.md](signature-scheme-upgrade.md).
