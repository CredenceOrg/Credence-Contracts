# Test Helper Library

This document outlines the test utilities available to **contributors** working on Credence Contracts. Instead of reinventing boilerplate for every test suite, we provide a centralized `testutils` crate alongside feature-gated helpers built directly into our contracts. 

Writing tests using these common primitives ensures our test suites remain readable, maintainable, and uniform across the workspace.

## The `testutils` Crate

The `crates/testutils` library provides common primitives needed across all contract test suites. 

### Generating Addresses

Instead of manually generating random bytes or using hardcoded identifiers, use the deterministic address generators from `testutils`. This ensures your tests communicate intent clearly.

```rust
use soroban_sdk::{Env, testutils::Address as _};
use testutils::{admin, user, attacker};

#[test]
fn test_access_control() {
    let env = Env::default();
    
    // Generate role-specific addresses
    let protocol_admin = admin(&env);
    let alice = user(&env);
    let malicious_actor = attacker(&env);
    
    // Use them directly in your test assertions or client calls
    assert_ne!(protocol_admin, malicious_actor);
}
```

### Generating Multiple Addresses

When a test needs a batch of unique participants (for example, a list of voters or recipients), use `generate_many` instead of hand-rolling a loop. It returns a Soroban `Vec<Address>` containing exactly `n` distinct addresses. Passing `n = 0` returns an empty vector.

```rust
use soroban_sdk::Env;
use testutils::generate_many;

#[test]
fn test_batch_of_voters() {
    let env = Env::default();
    let voters = generate_many(&env, 5);
    assert_eq!(voters.len(), 5);
}
```

For the common case of two different addresses (for example, a sender and a receiver), use `distinct_pair`. It returns a tuple of two addresses that are guaranteed not to be equal.

```rust
use soroban_sdk::Env;
use testutils::distinct_pair;

#[test]
fn test_transfer_participants() {
    let env = Env::default();
    let (sender, receiver) = distinct_pair(&env);
    assert_ne!(sender, receiver);
}
```

Both helpers are re-exported at the crate root as `testutils::generate_many` and `testutils::distinct_pair`.

### Ledger time and sequence

Use the ledger helpers to set a timestamp or sequence number, or to advance
time and ledgers without repeating `ledger().with_mut(...)` boilerplate.

```rust
use soroban_sdk::Env;
use testutils::{advance_ledgers, advance_time, set_sequence, set_timestamp};

fn prepare_ledger() {
    let env = Env::default();
    set_timestamp(&env, 1_000);
    advance_time(&env, 60);
    set_sequence(&env, 100);
    advance_ledgers(&env, 5);
}
```

`advance_time` and `advance_ledgers` check for overflow and panic rather than
silently wrapping. All four helpers are re-exported at the crate root.

### Stellar Asset Contract fixture

Use `register_stellar_asset` to register a Stellar Asset Contract with an
admin address. The helper returns the token address and its
`StellarAssetClient`, which can mint balances for test accounts.

```rust
use soroban_sdk::{testutils::Address as _, Address, Env};
use testutils::register_stellar_asset;

fn prepare_token_account() {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let (token_address, token_admin) = register_stellar_asset(&env, &admin);
    let account = Address::generate(&env);
    token_admin.mint(&account, &1_000);
}
```

The helper is re-exported as `testutils::register_stellar_asset`.

### Vector Deduplication

When tests require validating unique sets (e.g., ensuring a batch of items has no duplicates), use the stable deduplication helpers. These retain the original insertion order of elements.

```rust
use soroban_sdk::{Env, Vec};
use testutils::deduplicate_stable;

#[test]
fn test_batch_processing() {
    let env = Env::default();
    let mut inputs = Vec::new(&env);
    inputs.push_back(1u32);
    inputs.push_back(2u32);
    inputs.push_back(1u32); // Duplicate

    // Remove duplicates while preserving original insertion order
    let unique_inputs = deduplicate_stable(&env, &inputs);
    assert_eq!(unique_inputs.len(), 2);
}
```

### Consecutive-pair iteration

Use `pair_iter` to iterate over every consecutive `(this, next)` pair from a
Soroban `Vec<T>`. This is the idiomatic way to assert monotonicity, ordering
invariants, or transition guards without writing the sliding-window boilerplate
by hand.

For a vector of length `n` the function returns `n − 1` pairs. An empty or
single-element vector returns an empty `Vec`.

```rust
use soroban_sdk::{Env, Vec};
use testutils::pair_iter;

#[test]
fn test_sorted_ascending() {
    let env = Env::default();
    let mut scores: Vec<u32> = Vec::new(&env);
    scores.push_back(10);
    scores.push_back(20);
    scores.push_back(30);

    // Assert every adjacent pair is strictly increasing
    for (a, b) in pair_iter(&env, &scores) {
        assert!(a < b, "scores must be strictly ascending");
    }
}
```

The helper lives in `crates/testutils/src/vec.rs` and is re-exported at the
crate root as `testutils::pair_iter`.

## Contract-Specific Helpers (Feature Gated)

Many contracts compile test-only helpers when the `testutils` feature is enabled. For example, `credence_bond` exposes internal getters that bypass pagination for easier assertions in tests.

To use these in your test harness, ensure the feature is enabled in your `Cargo.toml`:

```toml
[dev-dependencies]
credence_bond = { path = "../../contracts/credence_bond", features = ["testutils"] }
```

### Example: Slash History Verification

Instead of paginating through `get_slash_history_page` in tests, use the feature-gated `get_slash_history` to retrieve the entire history in one call.

```rust
#[cfg(test)]
mod tests {
    use credence_bond::slash_history::testutils::get_slash_history;

    #[test]
    fn test_slashing_records() {
        let env = Env::default();
        // ... execute slash ...
        
        // Retrieve full history directly (only available in test builds)
        let history = get_slash_history(&env);
        assert_eq!(history.len(), 1);
    }
}
```

---
*For details on how the `testutils` feature gate is applied in release builds vs test builds, see [testutils-feature.md](../contracts/credence_bond/docs/testutils-feature.md).*
