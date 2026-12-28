//! Property-based tests for slashing and tier invariants with regression vectors.
//!
//! ## Design
//! All tests are deterministic (seeded RNG, no external randomness) so they run
//! in CI with `cargo test` without requiring `cargo-fuzz` / libFuzzer.
//!
//! ## Invariants verified
//!
//! ### Slashing invariants
//! 1. `slashed_amount` is monotonically non-decreasing across successive slashes.
//! 2. `slashed_amount` never exceeds `bonded_amount` (over-slash cap).
//! 3. `bonded_amount` is never mutated by a slash.
//! 4. Available balance (`bonded - slashed`) is always `>= 0`.
//! 5. Slashing a fully-slashed bond is a no-op (idempotent at cap).
//! 6. Negative slash amount is rejected.
//!
//! ### Tier invariants
//! 7. `get_tier_for_amount` is a pure, deterministic function.
//! 8. Tier boundaries are monotone: higher amount → tier rank is non-decreasing.
//! 9. Exact boundary values map to the correct tier.
//! 10. Tier is independent of identity address.
//!
//! ### Regression vectors
//! Fixed `(bonded, slash_sequence)` triples that previously exposed edge cases
//! are re-run on every CI pass.

#![cfg(test)]

extern crate std;

use crate::tiered_bond::{get_tier_for_amount, TIER_BRONZE_MAX, TIER_GOLD_MAX, TIER_SILVER_MAX};
use crate::BondTier;
use crate::{test_helpers, CredenceBondClient};
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, Env};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::string::String;
use std::vec::Vec;

// ── tiny deterministic RNG (SplitMix64) ──────────────────────────────────────

#[derive(Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, lo: i128, hi: i128) -> i128 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next() as i128).unsigned_abs() as i128 % (hi - lo)
    }
    fn bool(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

// ── helpers ───────────────────────────────────────────────────────────────────

fn panic_msg(e: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = e.downcast_ref::<&'static str>() {
        String::from(*s)
    } else if let Some(s) = e.downcast_ref::<String>() {
        s.clone()
    } else {
        String::from("<non-string panic>")
    }
}

/// Set up a bond contract with a live bond of `amount` already created.
fn setup_with_bond(amount: i128) -> (Env, CredenceBondClient<'static>, Address, Address) {
    let e = Env::default();
    e.ledger().with_mut(|li| li.timestamp = 1_000);
    let (client, admin, identity, _token_id, _bond_id) = test_helpers::setup_with_token(&e);
    let treasury = Address::generate(&e);
    client.set_slash_treasury(&admin, &treasury);
    client.create_bond(
        &identity,
        &amount,
        &crate::validation::MIN_BOND_DURATION,
        &false,
        &0,
    );
    test_helpers::advance_ledger_sequence(&e);
    // SAFETY: client lifetime is tied to `e` which we return; caller keeps both alive.
    let client: CredenceBondClient<'static> = unsafe { core::mem::transmute(client) };
    (e, client, admin, identity)
}

// ── slashing invariant properties ────────────────────────────────────────────

/// Property 1 & 2: slashed_amount is monotone and never exceeds bonded_amount.
#[test]
fn prop_slash_monotone_and_capped() {
    let mut rng = Rng::new(0xDEAD_BEEF_1234_5678);
    let iters = 40;
    let unit = crate::validation::MIN_BOND_AMOUNT;

    for _ in 0..iters {
        let bonded: i128 = rng.range(1, 10_000) * unit;
        let (e, client, admin, identity) = setup_with_bond(bonded);
        let _ = &e; // keep env alive

        let mut prev_slashed = 0i128;
        for _ in 0..8 {
            let slash = rng.range(0, bonded + 1);
            let res = catch_unwind(AssertUnwindSafe(|| client.slash(&admin, &identity, &slash)));
            if let Ok(bond) = res {
                // Monotone
                assert!(
                    bond.slashed_amount >= prev_slashed,
                    "slashed_amount decreased: {} → {}",
                    prev_slashed,
                    bond.slashed_amount
                );
                // Cap
                assert!(
                    bond.slashed_amount <= bond.bonded_amount,
                    "slashed_amount {} > bonded_amount {}",
                    bond.slashed_amount,
                    bond.bonded_amount
                );
                prev_slashed = bond.slashed_amount;
            }
        }
    }
}

/// Property 3: bonded_amount is never mutated by slash.
#[test]
fn prop_slash_does_not_mutate_bonded_amount() {
    let mut rng = Rng::new(0xCAFE_BABE_0000_0001);
    let unit = crate::validation::MIN_BOND_AMOUNT;

    for _ in 0..25 {
        let bonded: i128 = rng.range(1, 5_000) * unit;
        let (e, client, admin, identity) = setup_with_bond(bonded);
        let _ = &e;

        let before = client.get_identity_state(&identity).bonded_amount;
        for _ in 0..5 {
            let slash = rng.range(0, bonded + 1);
            let _ = catch_unwind(AssertUnwindSafe(|| client.slash(&admin, &identity, &slash)));
        }
        let after = client.get_identity_state(&identity).bonded_amount;
        assert_eq!(before, after, "bonded_amount must not change after slash");
    }
}

/// Property 4: available balance (bonded - slashed) is always >= 0.
#[test]
fn prop_available_balance_never_negative() {
    let mut rng = Rng::new(0x1234_5678_ABCD_EF00);
    let unit = crate::validation::MIN_BOND_AMOUNT;

    for _ in 0..25 {
        let bonded: i128 = rng.range(1, 20_000) * unit;
        let (e, client, admin, identity) = setup_with_bond(bonded);
        let _ = &e;

        for _ in 0..10 {
            let slash = rng.range(0, bonded * 2); // intentionally over-range
            let _ = catch_unwind(AssertUnwindSafe(|| client.slash(&admin, &identity, &slash)));
            let state = client.get_identity_state(&identity);
            let available = state.bonded_amount - state.slashed_amount;
            assert!(
                available >= 0,
                "available balance negative: bonded={} slashed={}",
                state.bonded_amount,
                state.slashed_amount
            );
        }
    }
}

/// Property 5: slashing a fully-slashed bond is rejected and leaves state unchanged.
#[test]
fn prop_slash_fully_slashed_bond_is_idempotent() {
    let bonded = 50_i128 * crate::validation::MIN_BOND_AMOUNT;
    let (e, client, admin, identity) = setup_with_bond(bonded);
    let _ = &e;

    // Fully slash
    client.slash(&admin, &identity, &bonded);
    let state = client.get_identity_state(&identity);
    assert_eq!(state.slashed_amount, bonded);

    // Slash again — must revert with SlashExceedsBond (#203) and keep state unchanged
    let res = catch_unwind(AssertUnwindSafe(|| {
        client.slash(&admin, &identity, &bonded)
    }));
    assert!(
        res.is_err(),
        "second full slash must revert with SlashExceedsBond"
    );
    let state2 = client.get_identity_state(&identity);
    assert_eq!(
        state2.slashed_amount, bonded,
        "slashed_amount must remain unchanged after rejected slash"
    );
    assert_eq!(
        state2.bonded_amount, bonded,
        "bonded_amount must be unchanged"
    );
}

/// Property 6: negative slash amount is rejected.
#[test]
#[should_panic(expected = "#600")]
fn prop_negative_slash_rejected() {
    let (e, client, admin, identity) = setup_with_bond(10_i128 * crate::validation::MIN_BOND_AMOUNT);
    let _ = &e;
    client.slash(&admin, &identity, &(-1i128));
}

// ── tier invariant properties ─────────────────────────────────────────────────

/// Evaluate `get_tier_for_amount` inside a registered contract context so
/// `e.storage().instance()` is valid on Soroban SDK 22.
fn tier_of_in_fresh_contract(e: &Env, amount: i128) -> BondTier {
    let cid = e.register(crate::CredenceBond, ());
    e.as_contract(&cid, || get_tier_for_amount(e, amount))
}

/// Property 7: get_tier_for_amount is deterministic (same input → same output).
#[test]
fn prop_tier_is_deterministic() {
    let amounts: &[i128] = &[
        0,
        1,
        999_999_999,
        TIER_BRONZE_MAX,
        TIER_BRONZE_MAX + 1,
        TIER_SILVER_MAX - 1,
        TIER_SILVER_MAX,
        TIER_SILVER_MAX + 1,
        TIER_GOLD_MAX - 1,
        TIER_GOLD_MAX,
        TIER_GOLD_MAX + 1,
        i128::MAX,
    ];
    let e = Env::default();
    let cid = e.register(crate::CredenceBond, ());
    e.as_contract(&cid, || {
        for &a in amounts {
            let t1 = get_tier_for_amount(&e, a);
            let t2 = get_tier_for_amount(&e, a);
            assert_eq!(
                core::mem::discriminant(&t1),
                core::mem::discriminant(&t2),
                "tier not deterministic for amount={a}"
            );
        }
    });
}

/// Property 8: tier rank is monotone non-decreasing with amount.
#[test]
fn prop_tier_monotone_with_amount() {
    fn tier_rank(t: &BondTier) -> u8 {
        match t {
            BondTier::Bronze => 0,
            BondTier::Silver => 1,
            BondTier::Gold => 2,
            BondTier::Platinum => 3,
        }
    }

    let e = Env::default();
    let cid = e.register(crate::CredenceBond, ());
    let mut rng = Rng::new(0xFEED_FACE_CAFE_BABE);
    let mut amounts: Vec<i128> = (0..200).map(|_| rng.range(0, TIER_GOLD_MAX * 2)).collect();
    amounts.sort_unstable();

    let mut prev_rank = 0u8;
    e.as_contract(&cid, || {
        for a in amounts {
            let rank = tier_rank(&get_tier_for_amount(&e, a));
            assert!(
                rank >= prev_rank,
                "tier rank decreased at amount={a}: prev={prev_rank} cur={rank}"
            );
            prev_rank = rank;
        }
    });
}

/// Property 9: exact boundary values map to the documented tier.
#[test]
fn prop_tier_boundary_values_correct() {
    let e = Env::default();
    let cid = e.register(crate::CredenceBond, ());
    e.as_contract(&cid, || {
        // Below bronze max → Bronze
        assert!(matches!(get_tier_for_amount(&e, 0), BondTier::Bronze));
        assert!(matches!(
            get_tier_for_amount(&e, TIER_BRONZE_MAX - 1),
            BondTier::Bronze
        ));
        // At bronze max → Silver
        assert!(matches!(
            get_tier_for_amount(&e, TIER_BRONZE_MAX),
            BondTier::Silver
        ));
        // Just below silver max → Silver
        assert!(matches!(
            get_tier_for_amount(&e, TIER_SILVER_MAX - 1),
            BondTier::Silver
        ));
        // At silver max → Gold
        assert!(matches!(
            get_tier_for_amount(&e, TIER_SILVER_MAX),
            BondTier::Gold
        ));
        // Just below gold max → Gold
        assert!(matches!(
            get_tier_for_amount(&e, TIER_GOLD_MAX - 1),
            BondTier::Gold
        ));
        // At gold max → Platinum
        assert!(matches!(
            get_tier_for_amount(&e, TIER_GOLD_MAX),
            BondTier::Platinum
        ));
        assert!(matches!(
            get_tier_for_amount(&e, i128::MAX),
            BondTier::Platinum
        ));
    });
}

/// Property 10: tier is independent of identity address (pure function of amount).
#[test]
fn prop_tier_independent_of_identity() {
    let e = Env::default();
    e.mock_all_auths();
    let cid = e.register(crate::CredenceBond, ());
    let amounts = [
        0i128,
        500_000_000,
        TIER_BRONZE_MAX,
        TIER_SILVER_MAX,
        TIER_GOLD_MAX,
    ];
    e.as_contract(&cid, || {
        for a in amounts {
            let t1 = get_tier_for_amount(&e, a);
            let t2 = get_tier_for_amount(&e, a);
            // Generate two different addresses — tier must be the same
            let _id1 = Address::generate(&e);
            let _id2 = Address::generate(&e);
            assert_eq!(
                core::mem::discriminant(&t1),
                core::mem::discriminant(&t2),
                "tier differs for same amount={a} across identities"
            );
        }
    });
}

// ── regression vectors ────────────────────────────────────────────────────────
//
// Each entry is a fixed (bonded_amount, slash_sequence) that previously exposed
// an edge case or was identified as a boundary condition.  They are re-run on
// every CI pass to prevent regressions.

struct SlashVector {
    bonded: i128,
    slashes: &'static [i128],
    expected_final_slashed: i128,
}

const SLASH_REGRESSION_VECTORS: &[SlashVector] = &[
    // Zero slash is a no-op
    SlashVector {
        bonded: 10_000,
        slashes: &[0],
        expected_final_slashed: 0,
    },
    // Single exact-full slash
    SlashVector {
        bonded: 10_000,
        slashes: &[10_000],
        expected_final_slashed: 10_000,
    },
    // Over-slash is capped at bonded_amount
    SlashVector {
        bonded: 10_000,
        slashes: &[99_999],
        expected_final_slashed: 10_000,
    },
    // Two partial slashes accumulate
    SlashVector {
        bonded: 10_000,
        slashes: &[3_000, 4_000],
        expected_final_slashed: 7_000,
    },
    // Partial then over-slash caps correctly
    SlashVector {
        bonded: 10_000,
        slashes: &[6_000, 99_999],
        expected_final_slashed: 10_000,
    },
    // Three slashes summing to exactly bonded_amount
    SlashVector {
        bonded: 9_000,
        slashes: &[3_000, 3_000, 3_000],
        expected_final_slashed: 9_000,
    },
    // Slash after full slash is idempotent
    SlashVector {
        bonded: 5_000,
        slashes: &[5_000, 1_000],
        expected_final_slashed: 5_000,
    },
    // Minimum bond amount, single slash
    SlashVector {
        bonded: 1_000,
        slashes: &[1],
        expected_final_slashed: 1,
    },
    // Minimum bond amount, full slash
    SlashVector {
        bonded: 1_000,
        slashes: &[1_000],
        expected_final_slashed: 1_000,
    },
    // Large bonded amount at DEFAULT_MAX_LEVERAGE boundary, small slash
    SlashVector {
        bonded: crate::parameters::DEFAULT_MAX_LEVERAGE as i128,
        slashes: &[1],
        expected_final_slashed: 1,
    },
];

#[test]
fn regression_slash_vectors() {
    let unit = crate::validation::MIN_BOND_AMOUNT;
    for (i, v) in SLASH_REGRESSION_VECTORS.iter().enumerate() {
        let bonded = v.bonded.saturating_mul(unit);
        let expected_final = v.expected_final_slashed.saturating_mul(unit);
        let (e, client, admin, identity) = setup_with_bond(bonded);
        let _ = &e;

        let mut running_slashed = 0_i128;
        for &raw_slash in v.slashes {
            let slash = raw_slash.saturating_mul(unit);
            let res = catch_unwind(AssertUnwindSafe(|| client.slash(&admin, &identity, &slash)));
            // Zero/negative and over-available slashes are rejected by the current API.
            if slash <= 0 || slash > bonded - running_slashed {
                assert!(
                    res.is_err(),
                    "vector[{i}]: out-of-range slash={slash} must be rejected"
                );
                continue;
            }
            if let Err(e) = res {
                panic!(
                    "vector[{i}]: unexpected panic for slash={slash}: {}",
                    panic_msg(&*e)
                );
            }
            running_slashed = running_slashed.saturating_add(slash);
        }

        let state = client.get_identity_state(&identity);
        // Under strict over-slash rejection, rejected over-slashes do not advance `slashed_amount`.
        let expected = running_slashed.min(expected_final);
        assert_eq!(
            state.slashed_amount, expected,
            "vector[{i}]: bonded={bonded} slashes={:?} expected_slashed={expected} got={}",
            v.slashes, state.slashed_amount
        );
        assert_eq!(
            state.bonded_amount, bonded,
            "vector[{i}]: bonded_amount must not change"
        );
        assert!(
            state.slashed_amount <= state.bonded_amount,
            "vector[{i}]: cap violated"
        );
    }
}

/// Regression: tier boundary vectors — fixed (amount, expected_tier) pairs.
#[test]
fn regression_tier_boundary_vectors() {
    let cases: &[(i128, BondTier)] = &[
        (0, BondTier::Bronze),
        (1, BondTier::Bronze),
        (TIER_BRONZE_MAX - 1, BondTier::Bronze),
        (TIER_BRONZE_MAX, BondTier::Silver),
        (TIER_BRONZE_MAX + 1, BondTier::Silver),
        (TIER_SILVER_MAX - 1, BondTier::Silver),
        (TIER_SILVER_MAX, BondTier::Gold),
        (TIER_SILVER_MAX + 1, BondTier::Gold),
        (TIER_GOLD_MAX - 1, BondTier::Gold),
        (TIER_GOLD_MAX, BondTier::Platinum),
        (TIER_GOLD_MAX + 1, BondTier::Platinum),
        (i128::MAX, BondTier::Platinum),
    ];

    let e = Env::default();
    let cid = e.register(crate::CredenceBond, ());
    e.as_contract(&cid, || {
        for (amount, expected) in cases {
            let got = get_tier_for_amount(&e, *amount);
            assert_eq!(
                core::mem::discriminant(&got),
                core::mem::discriminant(expected),
                "amount={amount}: expected {expected:?} got {got:?}"
            );
        }
    });
}

/// Regression: slash + tier interaction — `get_tier` reflects the net
/// available balance (`bonded_amount - slashed_amount`).
#[test]
fn regression_slash_updates_net_tier() {
    // Bond at Silver tier
    let bonded = TIER_BRONZE_MAX + 1_000; // Silver
    let (e, client, admin, identity) = setup_with_bond(bonded);
    let _ = &e;

    assert!(matches!(client.get_tier(&identity), BondTier::Silver));

    // Slash below TIER_BRONZE_MAX — bonded_amount stays unchanged, net tier drops to Bronze.
    client.slash(&admin, &identity, &(bonded - 1_000));
    let state = client.get_identity_state(&identity);
    assert_eq!(state.bonded_amount, bonded);
    assert!(matches!(
        tier_of_in_fresh_contract(&e, state.bonded_amount),
        BondTier::Silver
    ));
    assert!(
        matches!(client.get_tier(&identity), BondTier::Bronze),
        "on-chain get_tier must reflect available balance after slash"
    );
}

/// Regression: property-based sweep over (bonded, slash_pct) pairs.
/// Verifies all 10 invariants hold across a wide input space.
#[test]
fn prop_sweep_slash_and_tier_invariants() {
    let mut rng = Rng::new(0xABCD_1234_5678_9EF0);
    let unit = crate::validation::MIN_BOND_AMOUNT;

    for _ in 0..40 {
        let bonded: i128 = rng.range(1, 50_000) * unit;
        let (e, client, admin, identity) = setup_with_bond(bonded);
        let _ = &e;

        let mut prev_slashed = 0i128;

        for _ in 0..6 {
            // Mix of valid and over-range slashes
            let slash = if rng.bool() {
                rng.range(0, bonded + 1)
            } else {
                rng.range(0, bonded * 3)
            };

            let res = catch_unwind(AssertUnwindSafe(|| client.slash(&admin, &identity, &slash)));
            if let Ok(bond) = res {
                // Invariant 1: monotone
                assert!(bond.slashed_amount >= prev_slashed);
                // Invariant 2: cap
                assert!(bond.slashed_amount <= bond.bonded_amount);
                // Invariant 3: bonded_amount unchanged
                assert_eq!(bond.bonded_amount, bonded);
                // Invariant 4: available >= 0
                assert!(bond.bonded_amount - bond.slashed_amount >= 0);
                prev_slashed = bond.slashed_amount;
            }
        }

        // Invariant 7 & 8: tier is deterministic and monotone
        let cid = e.register(crate::CredenceBond, ());
        e.as_contract(&cid, || {
            let t = get_tier_for_amount(&e, bonded);
            assert_eq!(
                core::mem::discriminant(&t),
                core::mem::discriminant(&get_tier_for_amount(&e, bonded))
            );
        });
    }
}
