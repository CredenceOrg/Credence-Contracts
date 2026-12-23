# Credence Registry

The registry contract maps identity addresses to their bond contract addresses, enabling efficient forward and reverse lookups across the Credence trust protocol.

## Uniqueness Invariants

The registry enforces strict uniqueness at two levels:

| Invariant | Error code | Description |
|---|---|---|
| Identity uniqueness | `#400 IdentityAlreadyRegistered` | Each identity address may appear at most once in the forward mapping |
| Bond contract uniqueness | `#401 BondContractAlreadyRegistered` | Each bond contract address may appear at most once in the reverse mapping |

Both checks are enforced atomically inside `register`. A deactivated entry still occupies its storage slot and therefore still blocks re-registration — use `remove` to free the slot.

## Storage Layout

Per-identity data lives in **persistent** storage so that the instance entry (loaded on every invocation) stays constant-size and the cost of `is_paused`, `get_admin` and `get_bond_contract` does not grow with the registry:

| Key | Storage | Purpose |
|---|---|---|
| `IdentityToBond(identity)` | persistent | Forward mapping → `RegistryEntry` |
| `BondToIdentity(bond)` | persistent | Reverse mapping → identity |
| `AllowNonInterface(bond)` | persistent | Audit flag for bonds that opted out of the interface check |
| `IdentityAt(index)` | persistent | Identity at a given position in the insertion index |
| `IdentityIndex(identity)` | persistent | Position of an identity in the insertion index |
| `IdentityCount` | instance | Number of indexed identities (single `u32`) |

Every persistent read and write re-extends the entry's TTL (threshold `1_555_200`, target `3_110_400` ledgers), so a hot mapping is never archived while in use. The legacy `RegisteredIdentities` key is no longer read or written; its enum variant is kept so existing discriminants do not shift.

`register` appends to the index in O(1). `remove` is swap-and-pop: the tail identity is moved into the freed slot, both its `IdentityAt` and `IdentityIndex` entries are rewritten, and the tail keys are deleted — so the list stays gap-free and `get_identities_page` always returns contiguous insertion order.

## Operations

### `register(identity, bond_contract, allow_non_interface) → RegistryEntry`

Creates a new identity → bond mapping. Requires admin auth.

- Panics `#400` if `identity` already has an entry (active **or** deactivated).
- Panics `#401` if `bond_contract` is already mapped to any identity.
- Panics if `allow_non_interface = false` and the bond contract does not implement `supports_interface(IFACE_CREDENCE_BOND_V1)`.

### `deactivate(identity)`

Soft-deletes the entry by setting `active = false`. The storage keys remain; the identity and bond contract are **not** freed for re-use. Requires admin auth.

- Panics `#402` if identity is not registered.
- Panics `#404` if already deactivated.

### `reactivate(identity)`

Restores a soft-deleted entry to `active = true`. Requires admin auth.

- Panics `#402` if identity is not registered.
- Panics `#405` if already active.

### `remove(identity)`

Hard-deletes the entry. Removes the forward mapping (`identity → bond`), the reverse mapping (`bond → identity`), the `AllowNonInterface(bond)` flag and the two index entries (`IdentityAt`, `IdentityIndex`) from persistent storage. After removal both the identity and the bond contract are free to be re-registered. Requires admin auth.

- Panics `#402` if identity is not registered.
- Works on both active and deactivated entries.

### `get_bond_contract(identity) → RegistryEntry`

Forward lookup. Panics `#402` if not registered.

### `get_identity(bond_contract) → Address`

Reverse lookup. Panics `#403` if not registered.

### `is_registered(identity) → bool`

Returns `true` only if the entry exists **and** `active = true`.

### `get_identities_page(offset, limit) → Vec<Address>`

Returns at most `limit` identities (capped at `MAX_IDENTITIES_PAGE_SIZE = 200`) starting at `offset`, in insertion order. Reads only the requested slice: the cost is proportional to the page size, not to the registry size. Offsets at or past the end return an empty vector.

### `get_entries_page(offset, limit) → Vec<RegistryEntry>`

Returns at most `limit` full registry entries (capped at `MAX_IDENTITIES_PAGE_SIZE = 200`) starting at `offset`, in insertion order. Each `RegistryEntry` contains `identity`, `bond_contract`, `registered_at`, and `active`. Reads only the requested slice and extends the persistent TTL of each touched entry, avoiding individual RPC lookups per identity. Offsets at or past the end return an empty vector.

### `get_identity_count() → u32`

The total number of indexed identities. O(1) instance read; use it to compute the last page.

> **API change (issue #1629):** `get_all_identities()` has been removed. It returned an unbounded vector and could not survive a growing registry. Use `get_identities_page` for enumeration and the `identity_registered` event stream for off-chain indexing.

### `set_bond_code_hash(code_hash)`

Pins the expected bond WASM code hash used by `register_trustless`. Requires admin auth and is rejected while the registry is paused.

- Panics `#1` if the contract is not initialized.
- Panics `#106` while paused.
- Panics `#230` (`InvalidStringifiedBytes`) if `code_hash` is shorter than 32 bytes (including empty).
- Panics `#239` (`BytesTooLarge`) if `code_hash` is longer than 32 bytes.
- Emits `bond_code_hash_updated` with the new hash.

### `get_bond_code_hash() → Bytes`

Returns the pinned bond code hash, or an empty `Bytes` when no reference has been set. Available while paused.

### `register_trustless(caller, identity) → RegistryEntry`

Self-registration for bond contracts. The registry calls `get_contract_code_hash` back on `caller` and compares it constant-time against the pinned reference before writing either mapping direction. Requires the registry to be live (not paused) and `caller` to be a contract that reports the exact pinned hash.

- Panics `#1` if no hash has been pinned.
- Panics `#106` while paused.
- Panics `#407` (`ContractCodeVerificationFailed`) if the reported hash is not exactly the pinned 32-byte value.
- Panics `#400` / `#401` on identity or bond-slot conflicts; replaying the same call for the same identity is idempotent.
- Emits `bond_registered` with the created `RegistryEntry`.

## Remove / Reinsert Semantics

```
register(id, bond_A)   → ok
deactivate(id)         → soft-delete; id still blocks re-registration
register(id, bond_B)   → ERROR #400  (entry still in storage)

remove(id)             → hard-delete; both id and bond_A are freed
register(id, bond_B)   → ok  (fresh entry, new timestamp)
register(id2, bond_A)  → ok  (bond_A is also free again)
```

## Error Code Reference

| Code | Name | Trigger |
|---|---|---|
| `#400` | `IdentityAlreadyRegistered` | `register` called with an identity that already has a storage entry |
| `#401` | `BondContractAlreadyRegistered` | `register` called with a bond contract already mapped to another identity |
| `#402` | `IdentityNotRegistered` | `get_bond_contract`, `deactivate`, `reactivate`, or `remove` called for an unknown identity |
| `#403` | `BondContractNotRegistered` | `get_identity` called for an unknown bond contract |
| `#404` | `AlreadyDeactivated` | `deactivate` called on an already-inactive entry |
| `#405` | `AlreadyActive` | `reactivate` called on an already-active entry |

Non-registry-category codes raised by this contract:

| Code | Name | Trigger |
|---|---|---|
| `#1` | `NotInitialized` | admin-restricted entrypoints called before `initialize`, or `register_trustless` called before a hash is pinned |
| `#106` | `ContractPaused` | any pause-gated write (including `set_bond_code_hash`) called while paused |
| `#230` | `InvalidStringifiedBytes` | `set_bond_code_hash` called with fewer than 32 bytes |
| `#239` | `BytesTooLarge` | `set_bond_code_hash` called with more than 32 bytes |
| `#407` | `ContractCodeVerificationFailed` | `register_trustless` caller hash mismatch or malformed hash |
| `#408` | `UnsupportedInterface` | `register` with `allow_non_interface = false` and a bond that fails the interface check |

Part of the Credence protocol contracts.

## Known Simplifications

- There is no cross-contract binding between bond and registry at initialization.

See [known-simplifications.md](known-simplifications.md) for details and production paths.
