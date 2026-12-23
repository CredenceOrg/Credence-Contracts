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

### `DelegationType` (Enum)
* **`Attestation`**: Permission to vouch for identity claims.
* **`Management`**: Permission to perform administrative actions on behalf of the owner.

### `AttestationStatus` (Enum)
Used for checking the health of an attestation:
* **`Active`**: Found and valid.
* **`Revoked`**: Found but manually cancelled.
* **`NotFound`**: No record exists.

---

## Initialization

### `initialize(e: Env, admin: Address)`
Sets the contract administrator. 
* **Guard**: Panics with `"already initialized"` if called more than once.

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
Returns the raw `Delegation` struct. Panics if no record is found.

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
