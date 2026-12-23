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
* **Parameters**: `owner`, `delegate`, `delegation_type`, `expires_at`, `payload`.
* **Authorization**: `owner.require_auth()` and a `DomainTag::Delegate` payload bound to the current contract address.
* **Validation**: Applies the same expiry bounds as `delegate(...)` before nonce consumption, so an invalid over-long expiry cannot burn the owner's nonce.

### `revoke_delegation(...)`
Cancels a generic delegation.
* **Parameters**: `owner`, `delegate`, `delegation_type`.
* **Authorization**: Only the `owner` can revoke.
* **Logic**: Sets `revoked` to `true`.

### `revoke_attestation(...)`
A specific helper function to revoke permissions specifically of the `Attestation` type.
* **Parameters**: `attester` (the owner), `subject` (the delegate).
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
Returns the raw `Delegation` struct. Panics if no record is found. Pre-v2
entries are transparently upgraded in place on first read.

### `get_delegation_summary(...)`
**Signature**: `pub fn get_delegation_summary(e: Env, owner: Address, delegate: Address, delegation_type: DelegationType) -> DelegationSummary`
Returns an aggregated view including `revoked_at` and the persisted `scheme`.
For legacy entries, `scheme` reads as `0` (Ed25519) after lazy migration.

---

## Security & Error Reference

| Panic Message | Cause |
| :--- | :--- |
| `already initialized` | Attempted to re-run the `initialize` function. |
| `expiry must be in the future` | The `expires_at` provided is $\le$ current ledger timestamp. |
| `delegation expiry exceeds maximum duration` | The `expires_at` provided is greater than `now + MAX_DELEGATION_DURATION`. |
| `delegation not found` | Attempted to get or revoke a non-existent record. |
| `already revoked` | Attempted to revoke a delegation that is already in a revoked state. |

## Expiry Security Notes

`MAX_DELEGATION_DURATION` is currently `365 days`. This rejects unbounded
delegations such as `u64::MAX` while preserving normal short-lived delegation
flows. Expired delegations are invalid even if they have not been manually
revoked, and an owner may still revoke an expired record to preserve explicit
audit state.
