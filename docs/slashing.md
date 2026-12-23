# Slashing Mechanism

## Overview

The slashing mechanism is a governance-controlled penalty system that reduces a bond's value as punishment for misconduct, breach of obligations, or violations of protocol rules. Slashed funds represent a loss to the bonded identity while maintaining an accurate record for auditing and transparency.

## Core Concept

**Slashing** = Reducing `bonded_amount` availability by incrementing `slashed_amount`

- **Bonded Amount**: Total stake locked in the bond (i128)
- **Slashed Amount**: Cumulative penalty (i128)
- **Available Balance**: `bonded_amount - slashed_amount` — the only amount that can be slashed or withdrawn
- **Withdrawable Balance**: same as Available Balance

### Design Philosophy

1. **Monotonic**: Slashing only increases, never decreases (unless unslashing by admin)
2. **Fair**: Prevents over-slashing — slash requests above the remaining available balance (`bonded - slashed`) are rejected
3. **Transparent**: Events emit for all slashing operations; every slash is recorded in persistent history
4. **Accountable**: Only authorized governance can execute

## Authorization and Access Control

### Admin-Only Execution

The `slash_bond()` function can only be called by the contract admin:

```
Admin: Address stored at contract initialization
Caller: Must equal the stored admin address
Rejection: "not admin" panic if unauthorized
```

### Governance-Approved Slashing

Set the `GovernanceRequiredForSlash` flag with
`set_slash_requires_governance(admin, required)` to disable direct admin
slashing (both `slash` and `slash_bond` then panic with
`"governance approval required"`). With the flag enabled, slashes must go
through the governance flow in [`docs/governance.md`](governance.md):

1. Admin configures governors and quorum with `initialize_governance`.
2. Admin or a governor calls `propose_slash(proposer, identity, amount)`.
3. Governors (or their delegates, including delegation chains) vote with
   `governance_vote(voter, proposal_id, approve)` within the voting period.
4. Once quorum and majority are met, the proposer calls
   `execute_slash_with_governance(caller, proposal_id)`.

Executed proposals route through `slashing::slash_bond`, producing the same
slash history entry, treasury transfer, reward claim and events as a direct
admin slash.

### Security Properties

- ✅ Non-transferable: Admin role cannot be changed after initialization (in this version)
- ✅ Non-delegable: Admin must directly call slashing (no proxies)
- ✅ Auditable: All slashing events are logged on-chain

## Slashing Operations

There are two admin-facing entrypoints that both slash a bond and share the
same validation, arithmetic, and event contract described below:

- **`slash(admin, identity, amount) → IdentityBond`** — thin wrapper around
  the `slashing::slash_bond()` module function described in this section.
  Also appends a `SlashRecord` to persistent slash history and pays the
  caller a slashing reward.
- **`slash_bond(admin, identity, slash_amount, idempotency_salt) → i128`** —
  the reentrancy-guarded entrypoint documented in
  [Reentrancy-Guarded Entrypoint](#reentrancy-guarded-entrypoint-slash_bond)
  below. It does not append slash history or pay a reward, but emits the same
  `bond_slashed` event.

### slash(admin, identity, amount) → IdentityBond

Core slashing function.

**Behavior:**
1. Validates caller is the contract admin (panics if not)
2. Computes available balance = `bonded_amount - slashed_amount`
3. Rejects zero or negative slash amounts
4. Rejects slash requests above available balance
5. Updates bond state with new `slashed_amount` using checked arithmetic
6. Appends a normalized `SlashRecord` to persistent slash history
7. Emits `bond_slashed` event
8. Returns updated `IdentityBond` struct

**Arguments:**
- `admin: Address` - Caller claiming admin authority
- `identity: Address` - Bonded identity to slash
- `amount: i128` - Positive amount to slash

**Returns:**
- `IdentityBond` with updated `slashed_amount`

**Panics:**
- `"not admin"` if caller is not the contract admin
- `"no bond"` if no bond exists
- `"slash amount must be positive"` if `amount <= 0`
- `"slash exceeds bond"` if the request would make `slashed_amount > bonded_amount`
- `"slashing caused overflow"` if arithmetic overflows (unreachable in practice due to available-balance cap)

**Example:**

```rust
// Admin slashes 300 from a 1000-unit bond (0 previously slashed)
let bond = contract.slash(admin_address, identity_address, 300);
// bond.slashed_amount == 300
// bond.bonded_amount == 1000 (unchanged)
// available_balance == 700
```

### Reentrancy-Guarded Entrypoint: slash_bond(admin, identity, slash_amount, idempotency_salt) → i128

`slash_bond` is a second, reentrancy-guarded admin entrypoint used by callers
that need idempotency-salt replay protection and an atomic-lock guarantee
against callback reentrancy (see `on_slash` below). It shares the same
validation and event contract as `slash()`/`slashing::slash_bond()` above,
but does not append `SlashRecord` history or pay a slashing reward.

**Behavior:**
1. Validates the contract is not paused and the caller is the admin (panics if not).
2. Rejects `slash_amount <= 0` before the reentrancy lock is acquired.
3. Acquires the reentrancy lock.
4. Loads the bond for `identity`; rejects if missing or inactive.
5. Computes the new cumulative slashed amount with `checked_add` (rejects on
   overflow) and rejects if it would exceed `bonded_amount`.
6. Persists the updated bond state.
7. Emits `bond_slashed` with `(identity, slash_amount, total_slashed_amount)`.
8. Invokes the optional `on_slash` callback (if configured) while the lock is
   still held, so a reentrant call from the callback is rejected.
9. Releases the reentrancy lock and returns the new cumulative slashed amount.

**Arguments:**
- `admin: Address` — Caller claiming admin authority.
- `identity: Address` — Bonded identity to slash.
- `slash_amount: i128` — Positive amount to slash.
- `idempotency_salt: Bytes` — Caller-supplied salt, bounded to
  `validation::MAX_FINITE_BYTES_LENGTH` bytes.

**Returns:**
- The cumulative `slashed_amount` for `identity` after this call.

**Errors (`ContractError`):**
- `ContractPaused` if the contract is paused.
- `NotAdmin` / `NotInitialized` if the caller is not the configured admin.
- `InvalidBondAmount` if `slash_amount <= 0`.
- `BondNotFound` / `BondNotActive` if the bond is missing or inactive.
- `Overflow` if `slashed_amount + slash_amount` would overflow `i128`.
- `SlashExceedsBond` if the cumulative slash would exceed `bonded_amount`.
- `ReentrancyDetected` if called re-entrantly (e.g. from a hostile `on_slash` callback).

### Partial vs. Full Slashing

**Partial Slash:**  
Slash amount < bonded amount, leaving some withdrawable balance

```
Bonded: 1000
Slash: 300
Available: 1000 - 300 = 700
```

**Full Slash:**  
Slash amount >= bonded amount, leaving zero withdrawable balance

```
Bonded: 1000
Slash: 1000
Available: 1000 - 1000 = 0
```

### Over-Slash Prevention

Slash is bounded by the **available balance** (`bonded - slashed`), not just `bonded_amount`. A second slash cannot exceed what is actually withdrawable:

```
Bonded: 1000
Previous Slash: 700
Available: 1000 - 700 = 300
New Slash Request: 500
Result: rejected with "slash exceeds bond"
Final Slashed: 700
```

This is stricter than capping at `bonded_amount` alone and prevents any scenario where `slashed_amount` could exceed `bonded_amount`.

> **Note (issue #995):** Prior to this fix, `slashing::slash_bond()` silently capped
> the slash at the available balance instead of rejecting. The behavior is now
> consistent across both the `slash()` wrapper and the reentrancy-guarded
> `slash_bond()` entrypoint: **all over-available slash requests are rejected**
> (panic with `"slash exceeds bond"`), never silently capped.

## Slash History

Every successful call to `slash_bond()` appends a normalized `SlashRecord` to persistent storage, keyed by identity address and index.

### SlashRecord Schema

```rust
pub struct SlashRecord {
    pub identity: Address,        // Slashed identity
    pub slash_amount: i128,       // Validated amount slashed
    pub reason: Symbol,           // "admin_slash"
    pub timestamp: u64,           // Ledger timestamp at slash time
    pub total_slashed_after: i128,// Cumulative slashed_amount after this slash
}
```

### Query Functions

```rust
// Number of slash records for an identity (O(1) read)
get_slash_count(e, identity) -> u32

// Paginated records — preferred for production use
// offset: 0-based start index; limit: clamped to MAX_QUERY_LIMIT
get_slash_history_page(e, identity, offset, limit) -> Vec<SlashRecord>

// All records for an identity (ordered by index) — test/tooling only
get_slash_history(e, identity) -> Vec<SlashRecord>

// Single record by index
get_slash_record(e, identity, index) -> SlashRecord
```

> **Pagination:** For identities that may accumulate many slash records, prefer
> `get_slash_history_page` over `get_slash_history` to avoid exceeding the
> Soroban instruction budget. Use `get_slash_count` to drive the termination
> condition.

### Notes

- `slash_amount` in the record is the validated amount applied to the bond.
- Records are stored in `persistent` storage and survive ledger TTL extensions.
- Zero and negative slash amounts are rejected and do not append records.

## State Management

### Bond Structure

```rust
pub struct IdentityBond {
    pub identity: Address,          // Bonded identity
    pub bonded_amount: i128,        // Total stake (unchanged by slashing)
    pub slashed_amount: i128,       // Cumulative penalties
    pub bond_start: u64,            // Timestamp of bond creation
    pub bond_duration: u64,         // Lock-up duration
    pub active: bool,               // Is bond active
    pub is_rolling: bool,           // Auto-renew at end
    pub withdrawal_requested_at: u64, // Rolling bond withdrawal request time
    pub notice_period_duration: u64, // Rolling bond notice period
}
```

### Withdrawals and Slashing

**Withdrawal Logic:**

```rust
available_balance = bonded_amount - slashed_amount;
if withdraw_amount > available_balance {
    panic!("insufficient balance for withdrawal")
}
```

**Examples:**

| Bonded | Slashed | Available | Withdraw | Result |
|--------|---------|-----------|----------|--------|
| 1000   | 300     | 700       | 500      | ✅ OK |
| 1000   | 300     | 700       | 701      | ❌ Panic |
| 1000   | 1000    | 0         | 1        | ❌ Panic |

## Event Emission

### bond_slashed Event

Emitted whenever a bond is successfully slashed.

**Event Data:**
```
(Symbol: "bond_slashed")
- identity: Address of the slashed identity
- slash_amount: Amount just slashed (i128)
- total_slashed_amount: New cumulative slashed amount (i128)
```

**Audit Trail Value:**
- Off-chain indexing: Find all slashing events for an identity
- Transparency: Public record of governance actions
- Analytics: Track slashing patterns and severity

### Example Event Sequence

```rust
// Initial bond: 1000 units
client.create_bond(identity, 1000, ...);

// First slash: 300 units
client.slash(admin, identity, 300);
// Event: (identity, 300, 300)

// Second slash: 200 units
client.slash(admin, identity, 200);
// Event: (identity, 200, 500)

// Attempt third slash: 600 units (would exceed 1000)
client.slash(admin, identity, 600);
// Reverts: "slash exceeds bond"
```

## Security Considerations

### 1. Authorization Bypass Prevention

✅ **Admin Validation:**
```rust
// Rejects non-admin with "not admin" panic
validate_admin(e, caller);
```

✅ **State Consistency:**
- Bond must exist (panics if not)
- No state corruption on failed slash

### 2. Arithmetic Safety

✅ **Overflow Protection:**
```rust
let new_slashed = bond.slashed_amount
    .checked_add(amount)
    .expect("slashing caused overflow");
```

✅ **Over-Slash Prevention (available-balance bound):**
```rust
if new_slashed > bond.bonded_amount {
    panic!("slash exceeds bond");
}
```

### 3. State Mutation Safety

✅ **Atomic Updates:**
- Slash calculation verified before state update
- All validations before persist

✅ **No Partial States:**
- Bond either slashed completely or not at all
- Event only emitted on success

### 4. Withdrawal Integration

✅ **Available Balance Calculation:**
```rust
available = bonded_amount - slashed_amount
// Always verified >= withdrawal_amount
```

✅ **Never Over-Withdraw:**
- Slashing reduces available balance
- Withdrawal checks always pass with correct available calculation

## Test Coverage

### Reentrancy-Guarded Entrypoint (`slash_bond`)

[`contracts/credence_bond/tests/slash_bond_validation.rs`](../contracts/credence_bond/tests/slash_bond_validation.rs)
covers the `slash_bond(admin, identity, slash_amount, idempotency_salt)`
entrypoint specifically (issue #1039):

- Negative and zero `slash_amount` panic before any state changes.
- A positive slash succeeds, updates `slashed_amount`, and emits `bond_slashed`
  with `(identity, slash_amount, total_slashed_amount)`.
- The event's `total_slashed_amount` reflects the cumulative total across
  repeated calls, while `slash_amount` reflects only the latest increment.
- Slashing exactly up to `bonded_amount` succeeds; exceeding it (in a single
  call or cumulatively) panics with `SlashExceedsBond` rather than silently
  capping.
- A rejected call does not leave the reentrancy lock held — a subsequent
  valid call still succeeds.
- A non-admin caller is rejected.

Run in isolation with `cargo test -p credence_bond --test slash_bond_validation`.

### Legacy `slash()` / `slashing::slash_bond()` Wrapper (57 tests, 95%+ coverage)

1. **Basic Operations (4 tests)**
   - Successful slash execution
   - Small amount slashing
   - Exact half slashing
   - Full amount slashing

2. **Authorization (3 tests)**
   - Unauthorized rejection
   - Multiple unauthorized attempts
   - Identity cannot slash own bond

3. **Over-Slash Prevention (3 tests)**
   - Amount exceeds bonded
   - Way over amount
   - Max i128 value rejection

4. **Edge Cases (3 tests)**
   - Zero amount rejection
   - Negative amount rejection
   - Overflow prevention
   - Very large bonds (i128::MAX / 2)

5. **State Consistency (5 tests)**
   - Single slash recording
   - Cumulative slashing
   - Multiple accumulation
   - Other fields unchanged
   - State persistence

6. **Event Emission (3 tests)**
   - Event emitted on basic slash
   - Correct event data
   - Multiple events

7. **Withdrawal Integration (5 tests)**
   - Withdraw respects available balance
   - Over-withdrawal prevention
   - Fully slashed bonds cannot withdraw
   - Exact available balance withdrawal
   - Complex slash/withdraw sequences

8. **Cumulative Scenarios (5 tests)**
   - Cumulative over-cap rejection
   - Incremental slashing
   - Full slash prevents further slashing
   - Large amount accumulation

9. **State Persistence (2 tests)**
   - State persists across calls
   - Slash result matches get_state

10. **Error Messages (2 tests)**
    - "not admin" error
    - "no bond" error

11. **Available-Balance Bound (4 tests)**
    - Slash rejected above available (not bonded) after partial slash
    - Zero-available rejects further slashing
    - Available decreases after each slash
    - Slash after withdrawal respects new available

12. **Slash History Records (6 tests)**
    - Count increments per slash
    - Record fields (identity, amount, timestamp, total_slashed_after)
    - Cumulative total_slashed_after
    - Capped slash records actual amount
    - Zero slash appends record
    - Full history retrieval

## Usage Examples

### Example 1: Simple Penalty

```rust
// Admin slashes 10% of bond for minor violation
let bond = contract.slash(admin, identity, 100);
// slashed_amount increases from 0 to 100
// bonded_amount remains 1000
// withdrawable becomes 900
```

### Example 2: Escalating Penalties

```rust
// First offense: 5%
contract.slash(admin, identity, 50);
// slashed_amount = 50

// Second offense: 10%
contract.slash(admin, identity, 100);
// slashed_amount = 150 (cumulative)

// Third offense: 20%
contract.slash(admin, identity, 200);
// slashed_amount = 350 (if bonded >= 350)
```

### Example 3: Full Bond Forfeiture

```rust
// Severe violation: slash the remaining bond exactly
let bond = contract.slash(admin, identity, 1000);
// slashed_amount equals bonded_amount (1000)
// bonded_amount remains 1000
// withdrawable = 0
// Identity cannot withdraw
```

### Example 4: Slashing and Withdrawal Sequence

```rust
let bond = contract.create_bond(identity, 1000, ...);

// Slash 300
contract.slash(admin, identity, 300);
// available = 1000 - 300 = 700

// Withdraw 500 (less than available)
contract.withdraw(500);
// bonded_amount = 500, slashed_amount = 300, available = 200

// Try to withdraw 300 (more than available)
contract.withdraw(300);
// panics: "insufficient balance for withdrawal"
```

## Comparison with Other Mechanisms

### vs. Early Exit Penalty
- **Early Exit**: Charged to users, transferred to treasury, applies at withdrawal time
- **Slashing**: Imposed by governance, tracked in bond state, affects available balance

### vs. Bond Top-Up
- **Top-Up**: Increases bonded_amount (additive)
- **Slashing**: Increases slashed_amount (subtractive, can't be reversed without unslashing)

### vs. Bond Withdrawal
- **Withdrawal**: Reduces bonded_amount (removes funds)
- **Slashing**: Increases slashed_amount (blocks funds without removing)

## Future Enhancements

1. **Partial Unslashing**: Allow admin to reduce slashed_amount for appeals
2. **Treasury Integration**: Actual fund transfers to governance treasury
3. **Slashing Tiers**: Different slash amounts based on violation severity
4. **Timelocks**: Delay slash execution for governance safety
5. **Signaling**: Allow other addresses to propose slashing for governance review

## Treasury Transfer

After `slash_bond()` updates `slashed_amount` and persists state, it transfers `actual_slash_amount` tokens from the bond contract to the configured slash treasury:

```rust
// In slashing.rs — runs after state is persisted
if actual_slash_amount > 0 {
    transfer_slashed_funds_to_treasury(e, actual_slash_amount);
}
```

The treasury address is stored at `DataKey::SlashTreasury` and configured by:

```
set_slash_treasury(admin: Address, treasury: Address)
get_slash_treasury() -> Option<Address>
```

**If no treasury is configured, `slash()` reverts with `ContractError::TreasuryNotConfigured` (code 223).** This guarantees slashed capital is never silently dropped.

The transfer uses `token_integration::transfer_from_contract`, which includes the fee-on-transfer rejection check already applied to all other bond-side transfers.

## References

- [Security Analysis](../SECURITY_ANALYSIS.md)
- [Contract Tests](../contracts/credence_bond/src/test_slashing.rs)
- [Slashing Module](../contracts/credence_bond/src/slashing.rs)

## Evidence Storage (Issue #1926)

### Overview

Evidence can be submitted and stored on-chain to provide auditable proof supporting slash decisions. Evidence is keyed by proposal ID (typically the slash ID) and can be queried with pagination.

### Endpoints

#### submit_evidence(submitter, proposal_id, hash, hash_type, description) → u64

Submits evidence for a slash proposal.

**Arguments:**
- `submitter: Address` — Authority submitting evidence (must have auth)
- `proposal_id: u64` — ID of the slash proposal (typically slash ID)
- `hash: String` — Content hash (IPFS CID, SHA-256, etc., max 128 bytes)
- `hash_type: EvidenceType` — Type of hash (IPFS, SHA256, Other)
- `description: Option<String>` — Optional description (max 500 chars)

**Returns:**
- Evidence ID (u64) for reference

**Panics:**
- If hash is empty
- If hash exceeds 128 bytes
- If hash already exists (prevents duplicates)
- If description exceeds 500 characters

#### get_evidence(evidence_id) → Evidence

Retrieves a single evidence record by ID.

#### get_proposal_evidence(proposal_id) → Vec<u64>

Returns all evidence IDs for a proposal (not paginated—use `get_slash_evidence` for large result sets).

#### get_slash_evidence(proposal_id, start, limit) → Vec<Evidence>

Paginated retrieval of full evidence records for a proposal.

**Arguments:**
- `proposal_id: u64` — Slash proposal ID
- `start: u32` — Starting index (0-based)
- `limit: u32` — Maximum records (clamped to MAX_QUERY_LIMIT)

**Returns:**
- Vec of Evidence records (at most `limit` entries)

#### evidence_hash_exists(hash) → bool

Checks if a hash has been submitted (prevents duplicates).

#### get_evidence_count() → u64

Total number of evidence records in the system.

#### get_proposal_evidence_details(proposal_id) → Vec<Evidence>

Convenience function—returns all evidence records for a proposal (all at once, not paginated).

### Evidence Type

```rust
pub enum EvidenceType {
    IPFS,     // IPFS content identifier (CID)
    SHA256,   // SHA-256 hash
    Other,    // Other hash type
}
```

### Evidence Record

```rust
pub struct Evidence {
    pub id: u64,                           // Unique evidence ID
    pub proposal_id: u64,                  // Associated slash proposal/ID
    pub hash: String,                      // Content hash
    pub hash_type: EvidenceType,           // Type of hash
    pub description: Option<String>,       // Optional metadata
    pub submitted_by: Address,             // Submitter address
    pub submitted_at: u64,                 // Submission timestamp
}
```

### Best Practices

1. **Use IPFS for large documents** — Submit hash of full document, store content on IPFS
2. **Paginate large result sets** — Use `get_slash_evidence` with pagination for identities with many evidence items
3. **Keep hashes unique** — System rejects duplicate hashes; ensure different evidence uses different hashes
4. **Document evidence type** — Use description field to explain why evidence supports the slash


