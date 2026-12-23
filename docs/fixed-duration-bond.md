# Fixed Duration Bond Contract

A Soroban smart contract that allows users to lock USDC for a **fixed, predetermined time period**. After the lock expires, the owner may withdraw their full principal. Early withdrawal before expiry is permitted but incurs a configurable penalty fee.

---

## Overview

| Property             | Detail                                                            |
| -------------------- | ----------------------------------------------------------------- |
| **Package**          | `fixed_duration_bond`                                             |
| **Language**         | Rust / Soroban SDK 22.0                                           |
| **Token standard**   | SAC-compatible (USDC/any SAC token)                               |
| **Bond storage**     | Persistent — one active bond per owner address                    |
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
| `set_fee_config`     | `admin, treasury: Address, fee_bps: u32`        | Set optional bond-creation fee (basis points). 0 = disabled. The treasury receives collected fees. |
| `set_penalty_config` | `admin, treasury: Address, base_penalty_bps: u32` | Set default early-exit penalty and treasury for bonds created after this call. 0 bps disables early exit. |
| `collect_fees`       | `admin` → `i128`                                | Transfer all accrued creation fees to the configured fee treasury. Panics with `TreasuryNotConfigured` if no fee config is set, or `NoFeesToCollect` if accumulator is zero. |

### Bond Lifecycle

| Function         | Parameters                                                       | Description                                                          |
| ---------------- | ---------------------------------------------------------------- | -------------------------------------------------------------------- |
| `create_bond`    | `owner: Address, amount: i128, duration_secs: u64` → `FixedBond` | Lock `amount` USDC for `duration_secs`. One active bond per address. |
| `withdraw`       | `owner: Address` → `FixedBond`                                   | Withdraw full principal after lock period. Deactivates bond.         |
| `withdraw_early` | `owner: Address` → `FixedBond`                                   | Withdraw before lock period with penalty deducted.                   |

### Queries

| Function             | Parameters       | Returns                  | Description                                                            |
| -------------------- | ---------------- | ------------------------ | ---------------------------------------------------------------------- |
| `get_bond`           | `owner: Address` | `FixedBond`              | Returns bond state for `owner`. Panics if none.                        |
| `is_matured`         | `owner: Address` | `bool`                   | True if lock period has elapsed.                                       |
| `get_time_remaining` | `owner: Address` | `u64`                    | Seconds until maturity; 0 if already matured.                          |
| `get_fee_config`     | _(none)_         | `Option<(Address, u32)>` | Returns configured `(treasury, fee_bps)`, or `None` if unset.          |
| `get_penalty_config` | _(none)_         | `Option<(Address, u32)>` | Returns configured `(treasury, base_penalty_bps)`, or `None` if unset. |

---

## Data Structures

### `FixedBond`

```rust
pub struct FixedBond {
    pub owner: Address,
    pub amount: i128,              // net bonded amount (after creation fee)
    pub bond_start: u64,           // ledger timestamp at creation
    pub bond_duration: u64,        // lock period in seconds
    pub bond_expiry: u64,          // bond_start + bond_duration (pre-computed)
    pub penalty_bps: u32,          // early-exit penalty in bps (snapshotted at creation; 0 = disabled)
    pub penalty_treasury: Option<Address>, // treasury for early-exit penalty (snapshotted at creation)
    pub active: bool,              // false once withdrawn
}
```

---

## Security Properties

1. **Persistent bond storage** — Each owner's record is stored under `DataKey::Bond(owner)` in persistent storage, so reads do not load an ever-growing shared instance entry.
2. **TTL refresh** — Bond entries refresh their TTL on create and read. Instance storage refreshes on every contract entry point. Both use a 3,156,000-ledger threshold and extend-to TTL of 6,312,000 ledgers (Soroban's maximum entry TTL).
3. **Withdrawal cleanup** — Successful normal or early withdrawals remove the owner's record; the emitted withdrawal event remains the audit record, and the owner can bond again.
4. **Exact lock enforcement** — `withdraw` panics with `"lock period has not elapsed yet"` if called before `bond_expiry`.
5. **No early exit without penalty** — `withdraw_early` panics if `penalty_bps == 0` for the bond.
6. **Overflow-safe expiry** — `bond_start.checked_add(duration)` panics on overflow.
7. **One-bond-per-owner** — `create_bond` panics if an active bond already exists.
8. **Auth required** — `owner.require_auth()` on all mutating owner calls; `caller.require_auth()` + admin equality check on all admin calls.
9. **CEI pattern** — Bond state is removed from storage _before_ any token transfer.
10. **Positive amounts only** — `amount <= 0` panics.
11. **Bounded duration** — duration must be between 1 second and 365 days inclusive; out-of-range values panic.
12. **Fixed fee treasury** — `collect_fees` always pays the address stored in `FeeConfig.treasury`. The admin cannot redirect accumulated fees to an arbitrary address at collection time. Panics with `TreasuryNotConfigured` (error 223) if no fee config is set.
13. **Snapshotted penalty treasury** — `create_bond` copies `PenaltyConfig.treasury` into `FixedBond.penalty_treasury`. `withdraw_early` pays that snapshot, so a later `set_penalty_config` call cannot reroute an existing bond's penalty. Bonds created before this field existed fall back to the current `PenaltyConfig.treasury` (the `Option<Address>` is `None`).

---

## Events

| Event name        | Data                                        |
| ----------------- | ------------------------------------------- |
| `bond_created`    | `(net_amount, expiry_timestamp)`            |
| `bond_withdrawn`  | `net_amount`                                |
| `bond_early_exit` | `(net_amount, penalty, penalty_treasury)`   |
| `fees_collected`  | `(admin, fee_treasury, amount)`             |

---

## Example Usage (Rust test environment)

```rust
// Setup
client.initialize(&admin, &token);
client.set_fee_config(&admin, &fee_treasury, &500);     // 5% creation fee
client.set_penalty_config(&admin, &penalty_treasury, &1_000); // 10% early-exit penalty

// Create a 30-day bond of 100 USDC (100_000_000 in 6-decimal units)
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
assert_eq!(bond.bond_expiry, bond.bond_start + 30 * 86_400);
assert!(bond.active);

// Check how long is left
let remaining = client.get_time_remaining(&owner);

// After 30 days — normal withdrawal, full amount returned
// (advance ledger time past expiry)
client.withdraw(&owner);

// ---- Alternative: early exit with penalty ----
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
client.withdraw_early(&owner);
// owner receives 90 USDC, 10 USDC goes to configured treasury
```

---

## Test Coverage

35 tests across 9 groups:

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
