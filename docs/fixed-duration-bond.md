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
| `set_fee_config`     | `admin, treasury: Address, fee_bps: u32` | Set optional bond-creation fee (basis points). 0 = disabled; capped at `MAX_FEE_BPS` (1,000 = 10%). Values above panic with `InvalidFeeBps`. |
| `set_penalty_config` | `admin, base_penalty_bps: u32`           | Set default early-exit penalty for bonds created after this call. 0 = early exit disabled. |
| `collect_fees`       | `admin, recipient: Address` → `i128`     | Transfer all accrued creation fees to `recipient`. Panics if no fees.                      |
| Function                   | Parameters                               | Description                                                                                                                      |
| -------------------------- | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `initialize`               | `admin: Address, token: Address`         | One-time setup. Stores admin and token. Panics if called again.                                                                  |
| `propose_admin`            | `new_admin: Address`                     | Propose a new admin. Auth by the current admin. The transfer does not take effect until `accept_admin` is called.               |
| `accept_admin`             | _(none)_                                 | Finalise the pending admin transfer. Auth by the pending admin. Clears `PendingAdmin` and emits `admin_transferred`.            |
| `cancel_admin_proposal`    | _(none)_                                 | Cancel an outstanding admin proposal. Auth by the current admin. Panics with `NoPendingAdmin` if no proposal exists.            |
| `get_pending_admin`        | _(none)_ → `Option<Address>`             | Return the pending admin candidate, or `None` if no proposal is active.                                                         |
| `transfer_admin`           | `new_admin: Address`                     | Backward-compat shim — now delegates to `propose_admin`. The new admin must call `accept_admin` to complete the handover.       |
| `set_fee_config`           | `admin, treasury: Address, fee_bps: u32` | Set optional bond-creation fee (basis points). 0 = disabled.                                                                    |
| `set_penalty_config`       | `admin, base_penalty_bps: u32`           | Set default early-exit penalty for bonds created after this call. 0 = early exit disabled.                                      |
| `collect_fees`             | `admin, recipient: Address` → `i128`     | Transfer all accrued creation fees to `recipient`. Panics if no fees.                                                            |
| `pause`              | `admin: Address`                         | Block the entrypoints listed under [Emergency Pause](#emergency-pause). Idempotent.        |
| `unpause`            | `admin: Address`                         | Resume normal operation. Idempotent.                                                       |
| `set_fee_config`     | `admin, treasury: Address, fee_bps: u32`        | Set optional bond-creation fee (basis points). 0 = disabled. The treasury receives collected fees. |
| `set_penalty_config` | `admin, treasury: Address, base_penalty_bps: u32` | Set default early-exit penalty and treasury for bonds created after this call. 0 bps disables early exit. |
| `collect_fees`       | `admin` → `i128`                                | Transfer all accrued creation fees to the configured fee treasury. Panics with `TreasuryNotConfigured` if no fee config is set, or `NoFeesToCollect` if accumulator is zero. |
| Function             | Parameters                                          | Description                                                                                |
| -------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `initialize`         | `admin: Address, token: Address`                    | One-time setup. Stores admin and token. Panics if called again.                            |
| `set_fee_config`     | `admin: Address, treasury: Address, fee_bps: u32`   | Set optional bond-creation fee (basis points). 0 = disabled.                               |
| `set_penalty_config` | `admin: Address, treasury: Address, base_penalty_bps: u32` | Set default early-exit penalty for bonds created after this call. 0 = early exit disabled. |
| `collect_fees`       | `admin: Address, recipient: Address` → `i128`       | Transfer all accrued creation fees to `recipient`. Panics if no fees.                      |
| `transfer_admin`     | `new_admin: Address`                                | Transfer admin rights to `new_admin`. Requires current admin auth. Emits `admin_transferred`. |

### Governable Interface

The contract implements the `Governable` interface, exposing two additional entry points:

| Function    | Parameters          | Returns   | Description                                                                      |
| ----------- | ------------------- | --------- | -------------------------------------------------------------------------------- |
| `get_admin` | _(none)_            | `Address` | Returns the current admin address. Panics if the contract is not initialized.    |
| `set_admin` | `new_admin: Address`| _(none)_  | Alias for `transfer_admin`. Requires current admin auth. Emits `admin_transferred`. |

### Bond Lifecycle

| Function         | Parameters                                                        | Description                                                                                                      |
| ---------------- | ----------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `create_bond`    | `owner: Address, amount: i128, duration_secs: u64` → `FixedBond` | Lock `amount` USDC for `duration_secs`. One active bond per address.                                             |
| `withdraw`       | `owner: Address` → `FixedBond`                                    | Withdraw full principal after lock period. **Deletes the bond record** — a subsequent `get_bond` returns `BondNotFound`. |
| `withdraw_early` | `owner: Address` → `FixedBond`                                    | Withdraw before lock period with penalty deducted. **Deletes the bond record** — a subsequent `get_bond` returns `BondNotFound`. |

### Queries

| Function             | Parameters       | Returns                  | Description                                                            |
| -------------------- | ---------------- | ------------------------ | ---------------------------------------------------------------------- |
| `get_bond`           | `owner: Address` | `FixedBond`              | Returns bond state for `owner`. Panics with `BondNotFound` if none (including after withdrawal). |
| `is_matured`         | `owner: Address` | `bool`                   | True if lock period has elapsed.                                       |
| `get_time_remaining` | `owner: Address` | `u64`                    | Seconds until maturity; 0 if already matured.                          |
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

## Emergency Pause

The admin can halt the contract with `pause(admin)` and resume it with `unpause(admin)`. Unlike the multi-sig flow in [emergency.md](emergency.md), there are no pause signers or proposals: the admin's call takes effect immediately. Any other caller is rejected with `NotAdmin`.

| Entrypoint       | While paused                      | Reason                                                              |
| ---------------- | --------------------------------- | ------------------------------------------------------------------- |
| `create_bond`    | Rejected with `ContractPaused`    | No new funds enter during an incident.                              |
| `withdraw_early` | Rejected with `ContractPaused`    | Early exit is optional and also pays the penalty treasury.          |
| `collect_fees`   | Rejected with `ContractPaused`    | Protocol revenue can wait until the incident is resolved.           |
| `withdraw`       | **Allowed**                       | Owners can always exit matured bonds; a pause cannot trap principal. |

- Queries and admin configuration (`set_fee_config`, `set_penalty_config`, `transfer_admin`, `set_admin`) stay available.
- Pausing does not extend or stop the lock period: bonds keep maturing while paused.
- `withdraw` still transfers through the configured token, so it can fail if the token itself is frozen or broken.
- `pause` and `unpause` are idempotent. Repeating a call succeeds, changes nothing and emits no event.

---

## Data Structures

### `FixedBond`

```rust
pub struct FixedBond {
    pub id: u64,             // per-owner bond id (0 for migrated legacy bonds)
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

1. **Persistent bond storage** — Each record is stored under `DataKey::Bond(owner, bond_id)` in persistent storage, with `DataKey::NextBondId(owner)` and `DataKey::OwnerBonds(owner)` tracking id allocation and listing.
2. **TTL refresh** — Bond entries refresh their TTL on create and read. Instance storage refreshes on every contract entry point. Both use a 3,156,000-ledger threshold and extend-to TTL of 6,312,000 ledgers (Soroban's maximum entry TTL).
3. **Withdrawal cleanup** — Successful normal or early withdrawals remove the owner's record from storage; the emitted withdrawal event remains the audit record, and the owner can bond again.
4. **Exact lock enforcement** — `withdraw` panics with `LockupNotExpired` if called before `bond_expiry`.
5. **No early exit without penalty** — `withdraw_early` panics if `penalty_bps == 0` for the bond.
6. **Overflow-safe expiry** — `bond_start.checked_add(duration)` panics on overflow.
7. **One-bond-per-owner** — `create_bond` panics if an active bond already exists.
8. **Auth required** — `owner.require_auth()` on all mutating owner calls; current admin `require_auth()` + equality check on all admin calls.
3. **Withdrawal cleanup** — Successful normal or early withdrawals remove that bond record; the emitted withdrawal event (carrying `bond_id`) remains the audit record, and other bonds owned by the same address are unaffected.
4. **Exact lock enforcement** — `withdraw` panics with `"lock period has not elapsed yet"` if called before `bond_expiry`.
5. **No early exit without penalty** — `withdraw_early` panics if `penalty_bps == 0` for the bond.
6. **Overflow-safe expiry** — `bond_start.checked_add(duration)` panics on overflow.
7. **Concurrent bonds with a cap** — An owner may hold multiple active bonds keyed by id, capped at 32 (`StorageCapReached`).
8. **Auth required** — `owner.require_auth()` on all mutating owner calls; `caller.require_auth()` + admin equality check on all admin calls.
9. **CEI pattern** — Bond state is removed from storage _before_ any token transfer.
10. **Positive amounts only** — `amount <= 0` panics.
11. **Bounded duration** — duration must be between 1 second and 365 days inclusive; out-of-range values panic.
12. **Bounded creation fee** — `fee_bps` must be at most `MAX_FEE_BPS` (1,000 bps = 10%); higher values panic with `InvalidFeeBps`. `create_bond` also rejects with `InvalidBondAmount` any bond whose net amount after fees would be zero, before writing state.
12. **Two-step admin transfer** — Admin handover requires two separate transactions: `propose_admin` by the current admin followed by `accept_admin` by the pending admin. A single compromised transaction or typo cannot silently move governance. `cancel_admin_proposal` lets the current admin abort an in-flight proposal at any time before acceptance.
12. **Fixed fee treasury** — `collect_fees` always pays the address stored in `FeeConfig.treasury`. The admin cannot redirect accumulated fees to an arbitrary address at collection time. Panics with `TreasuryNotConfigured` (error 223) if no fee config is set.
13. **Snapshotted penalty treasury** — `create_bond` copies `PenaltyConfig.treasury` into `FixedBond.penalty_treasury`. `withdraw_early` pays that snapshot, so a later `set_penalty_config` call cannot reroute an existing bond's penalty. Bonds created before this field existed fall back to the current `PenaltyConfig.treasury` (the `Option<Address>` is `None`).

---

## Events

| Event name                  | Data                             |
| --------------------------- | -------------------------------- |
| `bond_created`              | `(net_amount, expiry_timestamp)` |
| `bond_withdrawn`            | `net_amount`                     |
| `bond_early_exit`           | `(net_amount, penalty)`          |
| `fees_collected`            | `(admin, recipient, amount)`     |
| `admin_proposed`            | `(current_admin, new_admin)`     |
| `admin_transferred`         | `(old_admin, new_admin)`         |
| `admin_proposal_cancelled`  | `(current_admin, pending_admin)` |
| Event name        | Data                             |
| ----------------- | -------------------------------- |
| `bond_created`    | `(bond_id, net_amount, expiry_timestamp)` |
| `bond_withdrawn`  | `(bond_id, net_amount)`                   |
| `bond_early_exit` | `(bond_id, net_amount, penalty)`          |
| `fees_collected`  | `(admin, recipient, amount)`     |
| `paused`          | `admin`                          |
| `unpaused`        | `admin`                          |
| Event name        | Data                                        |
| ----------------- | ------------------------------------------- |
| `bond_created`    | `(net_amount, expiry_timestamp)`            |
| `bond_withdrawn`  | `net_amount`                                |
| `bond_early_exit` | `(net_amount, penalty, penalty_treasury)`   |
| `fees_collected`  | `(admin, fee_treasury, amount)`             |
All events are published via `e.events().publish((topic,), data)`. The topic is a `Symbol`; data is a tuple or scalar as shown.

| Event name           | Topic symbol          | Data tuple                           | Emitted by                        |
| -------------------- | --------------------- | ------------------------------------ | --------------------------------- |
| `initialized`        | `"initialized"`       | `(admin: Address, token: Address)`   | `initialize`                      |
| `fee_config_set`     | `"fee_config_set"`    | `fee_bps: u32`                       | `set_fee_config`                  |
| `penalty_config_set` | `"penalty_config_set"`| `base_penalty_bps: u32`              | `set_penalty_config`              |
| `bond_created`       | `("bond_created", owner: Address)` | `(net_amount: i128, expiry: u64)` | `create_bond`              |
| `bond_withdrawn`     | `("bond_withdrawn", owner: Address)` | `net_amount: i128`             | `withdraw`                        |
| `bond_early_exit`    | `("bond_early_exit", owner: Address)` | `(net_amount: i128, penalty: i128)` | `withdraw_early`         |
| `fees_collected`     | `"fees_collected"`    | `(admin: Address, recipient: Address, amount: i128)` | `collect_fees`  |
| `admin_transferred`  | `"admin_transferred"` | `(old_admin: Address, new_admin: Address)` | `transfer_admin` / `set_admin` |

> **Note on topic shape:** `bond_created`, `bond_withdrawn`, and `bond_early_exit` use a two-element topic tuple `(symbol, owner)`. All other events use a single-element topic tuple `(symbol,)`.

---

## Example Usage (Rust test environment)

```rust
// Setup
client.initialize(&admin, &token);
client.set_fee_config(&admin, &fee_treasury, &500);     // 5% creation fee
client.set_penalty_config(&admin, &penalty_treasury, &1_000); // 10% early-exit penalty
client.set_penalty_config(&admin, &treasury, &1_000); // 10% early-exit penalty

// Create a 30-day bond of 100 USDC (100_000_000 in 6-decimal units)
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
assert_eq!(bond.bond_expiry, bond.bond_start + 30 * 86_400);
assert!(bond.active);

// Check how long is left
let remaining = client.get_time_remaining(&owner, &bond.id);

// After 30 days — normal withdrawal, full amount returned
// (advance ledger time past expiry)
client.withdraw(&owner);
// bond record is now deleted; get_bond(&owner) would panic with BondNotFound
client.withdraw(&owner, &bond.id);

// ---- Alternative: early exit with penalty ----
let bond = client.create_bond(&owner, &100_000_000, &(30 * 86_400));
client.withdraw_early(&owner, &bond.id);
// owner receives 90 USDC, 10 USDC goes to configured treasury
// bond record is now deleted

// ---- Admin management ----
// Transfer admin to a new address
client.transfer_admin(&new_admin);  // current admin must auth
// Or via the Governable interface:
client.set_admin(&new_admin);
// Query current admin
let current = client.get_admin();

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
