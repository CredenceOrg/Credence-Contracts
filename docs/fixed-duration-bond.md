# Fixed Duration Bond Contract

A Soroban smart contract that allows users to lock USDC for a **fixed, predetermined time period**. After the lock expires, the owner may withdraw their full principal. Early withdrawal before expiry is permitted but incurs a configurable penalty fee.

---

## Overview

| Property             | Detail                                                            |
| -------------------- | ----------------------------------------------------------------- |
| **Package**          | `fixed_duration_bond`                                             |
| **Language**         | Rust / Soroban SDK 22.0                                           |
| **Token standard**   | SAC-compatible (USDC/any SAC token)                               |
| **Bond storage**     | Persistent — up to 32 concurrent active bonds per owner address   |
| **Bond record TTL** | Extended to the Soroban maximum (~1 year) on create and access      |
| **Withdrawn records** | Removed after successful withdrawal; withdrawal events remain the audit record |
| **Instance TTL**     | Extended to the Soroban maximum on every contract entry point      |
| **Security pattern** | Checks-Effects-Interactions (state written before token transfer) |

---

## Contract Functions

### Admin

| Function             | Parameters                               | Description                                                                                |
| -------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------ |
| `initialize`         | `admin: Address, token: Address`         | One-time setup. Stores admin and token. Panics if called again.                            |
| `set_fee_config`     | `admin, treasury: Address, fee_bps: u32` | Set optional bond-creation fee (basis points). 0 = disabled.                               |
| `set_penalty_config` | `admin, base_penalty_bps: u32`           | Set default early-exit penalty for bonds created after this call. 0 = early exit disabled. |
| `collect_fees`       | `admin, recipient: Address` → `i128`     | Transfer all accrued creation fees to `recipient`. Panics if no fees.                      |

### Bond Lifecycle

| Function         | Parameters                                                       | Description                                                                 |
| ---------------- | ---------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `create_bond`    | `owner: Address, amount: i128, duration_secs: u64` → `FixedBond` | Lock `amount` USDC for `duration_secs`, assigning the next per-owner id.    |
| `withdraw`       | `owner: Address, bond_id: u64` → `FixedBond`                     | Withdraw full principal after lock period. Deactivates the bond.            |
| `withdraw_early` | `owner: Address, bond_id: u64` → `FixedBond`                     | Withdraw before lock period with penalty deducted.                          |

### Queries

| Function             | Parameters                          | Returns                  | Description                                                            |
| -------------------- | ----------------------------------- | ------------------------ | ---------------------------------------------------------------------- |
| `get_bond`           | `owner: Address, bond_id: u64`      | `FixedBond`              | Returns bond state for `(owner, bond_id)`. Panics if none.             |
| `is_matured`         | `owner: Address, bond_id: u64`      | `bool`                   | True if lock period has elapsed.                                       |
| `get_time_remaining` | `owner: Address, bond_id: u64`      | `u64`                    | Seconds until maturity; 0 if already matured.                          |
| `get_bonds`          | `owner, start: u32, limit: u32`     | `Vec<FixedBond>`         | Paginated active bonds for `owner` in creation order.                  |
| `get_fee_config`     | _(none)_         | `Option<(Address, u32)>` | Returns configured `(treasury, fee_bps)`, or `None` if unset.          |
| `get_penalty_config` | _(none)_         | `Option<(Address, u32)>` | Returns configured `(treasury, base_penalty_bps)`, or `None` if unset. |

---

## Data Structures

### `FixedBond`

```rust
pub struct FixedBond {
    pub id: u64,             // per-owner bond id (0 for migrated legacy bonds)
    pub owner: Address,
    pub amount: i128,        // net bonded amount (after creation fee)
    pub bond_start: u64,     // ledger timestamp at creation
    pub bond_duration: u64,  // lock period in seconds
    pub bond_expiry: u64,    // bond_start + bond_duration (pre-computed)
    pub penalty_bps: u32,    // early-exit penalty in bps (0 = disabled)
    pub active: bool,        // false once withdrawn
}
```

---

## Security Properties

1. **Persistent bond storage** — Each record is stored under `DataKey::Bond(owner, bond_id)` in persistent storage, with `DataKey::NextBondId(owner)` and `DataKey::OwnerBonds(owner)` tracking id allocation and listing.
2. **TTL refresh** — Bond entries refresh their TTL on create and read. Instance storage refreshes on every contract entry point. Both use a 3,156,000-ledger threshold and extend-to TTL of 6,312,000 ledgers (Soroban's maximum entry TTL).
3. **Withdrawal cleanup** — Successful normal or early withdrawals remove that bond record; the emitted withdrawal event (carrying `bond_id`) remains the audit record, and other bonds owned by the same address are unaffected.
4. **Exact lock enforcement** — `withdraw` panics with `"lock period has not elapsed yet"` if called before `bond_expiry`.
5. **No early exit without penalty** — `withdraw_early` panics if `penalty_bps == 0` for the bond.
6. **Overflow-safe expiry** — `bond_start.checked_add(duration)` panics on overflow.
7. **Concurrent bonds with a cap** — An owner may hold multiple active bonds keyed by id, capped at 32 (`StorageCapReached`).
8. **Auth required** — `owner.require_auth()` on all mutating owner calls; `caller.require_auth()` + admin equality check on all admin calls.
9. **CEI pattern** — Bond state is removed from storage _before_ any token transfer.
10. **Positive amounts only** — `amount <= 0` panics.
11. **Bounded duration** — duration must be between 1 second and 365 days inclusive; out-of-range values panic.

---

## Events

| Event name        | Data                             |
| ----------------- | -------------------------------- |
| `bond_created`    | `(bond_id, net_amount, expiry_timestamp)` |
| `bond_withdrawn`  | `(bond_id, net_amount)`                   |
| `bond_early_exit` | `(bond_id, net_amount, penalty)`          |
| `fees_collected`  | `(admin, recipient, amount)`     |

---

## Example Usage (Rust test environment)

```rust
// Setup
client.initialize(&admin, &token);
client.set_penalty_config(&admin, &1_000); // 10% early-exit penalty

// Create a 30-day bond of 100 USDC (100_000_000 in 6-decimal units)
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
assert_eq!(bond.bond_expiry, bond.bond_start + 30 * 86_400);
assert!(bond.active);

// Check how long is left
let remaining = client.get_time_remaining(&owner, &bond.id);

// After 30 days — normal withdrawal, full amount returned
// (advance ledger time past expiry)
client.withdraw(&owner, &bond.id);

// ---- Alternative: early exit with penalty ----
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
client.withdraw_early(&owner, &bond.id);
// owner receives 90 USDC, 10 USDC goes to configured treasury

// ---- Multiple concurrent bonds ----
let b1 = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
let b2 = client.create_bond(&owner, &100_000_000, &(90 * 86_400));
let page = client.get_bonds(&owner, &0, &10);
client.withdraw(&owner, &b1.id);
```

---

## Legacy Migration

Pre-existing single-bond entries stored under the legacy `Bond(owner)` key are migrated on first read or write to `Bond(owner, 0)`, appear in the owner index as id 0, and remain withdrawable with `bond_id = 0` via `withdraw`, `withdraw_early`, `get_bond`, `is_matured`, and `get_time_remaining`.

---

## Test Coverage

The suite covers single-bond regression paths plus multiple concurrent bonds,
paginated `get_bonds`, the 32-bond active cap, and legacy-key migration:

| Group                       | Tests |
| --------------------------- | ----- |
| Initialization              | 2     |
| Bond creation — happy path  | 4     |
| Bond creation — error paths | 5     |
| Maturity checks             | 5     |
| Normal withdrawal           | 5     |
| Early withdrawal            | 6     |
| Fee config / collection     | 4     |
| Re-bond after withdrawal    | 1     |
| Penalty config + queries    | 3     |
