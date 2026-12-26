//! Cross-test harness checks: variant coverage must share one generation counter.
//!
//! Regression target: adding one enum variant used to require bumping unrelated
//! manual counts (`ALL_VARIANTS_COUNT` vs `all_variants().len()` vs
//! `test_is_recoverable_exhaustive` cases) that drifted to wildly different
//! values (e.g. 94 vs 96, later 102 vs 104 vs 110). The shared
//! `variant_table.rs` is authoritative; these tests fail if parallel counters
//! reappear.

// Off-chain test binary, not deployed WASM (issue #713 exemption).
#![allow(clippy::disallowed_macros)]

use credence_errors::ContractError;

include!("../variant_table.rs");

/// Names of the variants declared in `pub enum ContractError` in `src/lib.rs`,
/// in source order. Parsing the source keeps this test independent of the
/// table it checks, so neither can drift without the other noticing.
fn declared_variants() -> std::vec::Vec<std::string::String> {
    let source = include_str!("../src/lib.rs");
    let start = source
        .find("pub enum ContractError {")
        .expect("`pub enum ContractError` must exist in src/lib.rs");
    let body = &source[start..];
    let end = body
        .find("\n}")
        .expect("`pub enum ContractError` must be closed");
    body[..end]
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with("//") || line.starts_with('#') {
                return None;
            }
            let (name, rest) = line.split_once('=')?;
            let name = name.trim();
            let is_variant = name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && rest.trim().trim_end_matches(',').parse::<u32>().is_ok();
            is_variant.then(|| name.to_string())
        })
        .collect()
}

#[test]
fn variant_table_length_is_the_canonical_generation() {
    let declared = declared_variants();
    assert_eq!(
        ALL_VARIANTS.len(),
        declared.len(),
        "Add one row to `variant_table.rs` per new `ContractError` variant; \
         do not maintain separate manual counts in other test files.",
    );
}

#[test]
fn variant_table_has_exactly_one_row_per_declared_variant() {
    let declared = declared_variants();
    let mut unique = std::collections::BTreeSet::new();
    for name in &declared {
        assert!(
            unique.insert(name.as_str()),
            "`{name}` is declared twice in src/lib.rs"
        );
    }
    for name in &declared {
        let rows = ALL_VARIANTS
            .iter()
            .filter(|(label, _)| label == name)
            .count();
        assert_eq!(
            rows, 1,
            "`{name}` must appear exactly once in variant_table.rs (found {rows})"
        );
    }
    for (label, _) in ALL_VARIANTS {
        assert!(
            unique.contains(label),
            "variant_table.rs row `{label}` has no matching variant in src/lib.rs"
        );
    }
}

#[test]
fn variant_table_covers_every_expected_wire_code_once() {
    let mut seen: std::vec::Vec<u32> = std::vec::Vec::with_capacity(ALL_VARIANTS.len());
    for (name, variant) in ALL_VARIANTS {
        let code = *variant as u32;
        assert!(
            !seen.contains(&code),
            "variant `{name}` wire code {code} is duplicated in `variant_table.rs`",
        );
        seen.push(code);
    }
    assert_eq!(seen.len(), ALL_VARIANTS.len());
}

#[test]
#[should_panic(expected = "GENERATION DRIFT")]
fn stale_manual_count_differs_from_table_length() {
    // Sad-path regression: simulates bumping only one manual counter while
    // the enum grew by two variants (94 vs 96 on main before this fix).
    const STALE_MANUAL_COUNT: usize = ALL_VARIANTS.len() - 2;
    assert_eq!(
        ALL_VARIANTS.len(),
        STALE_MANUAL_COUNT,
        "GENERATION DRIFT: `variant_table.rs` has {} variants but a stale \
         manually-maintained counter said {STALE_MANUAL_COUNT}. Use \
         `ALL_VARIANTS.len()` instead of parallel counts.",
        ALL_VARIANTS.len(),
    );
}
