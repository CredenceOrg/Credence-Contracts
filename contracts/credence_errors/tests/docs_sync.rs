//! Integration test verifying that `docs/errors.md` stays in sync with
//! `credence_errors::ContractError` (`variant_table.rs`).

// Off-chain test binary, not deployed WASM (issue #713 exemption).
#![allow(clippy::disallowed_macros)]

extern crate std;
use credence_errors::ContractError;

include!("../variant_table.rs");

const DOCS_ERRORS: &str = include_str!("../../../docs/errors.md");

/// Parse `| <code> | \`<Name>\` | ...` rows from `docs/errors.md`.
fn parse_doc_rows() -> std::vec::Vec<(u32, &'static str, &'static str)> {
    let mut rows = std::vec::Vec::new();
    for line in DOCS_ERRORS.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let mut cols = trimmed.split('|').skip(1);
        let Some(code_col) = cols.next() else {
            continue;
        };
        let Some(name_col) = cols.next() else {
            continue;
        };
        let Ok(code) = code_col.trim().parse::<u32>() else {
            continue;
        };
        let name_trimmed = name_col.trim();
        if !name_trimmed.starts_with('`') || !name_trimmed.ends_with('`') || name_trimmed.len() < 3
        {
            continue;
        }
        let name = &name_trimmed[1..name_trimmed.len() - 1];
        rows.push((code, name, trimmed));
    }
    rows
}

#[test]
fn docs_errors_matches_variant_table() {
    let rows = parse_doc_rows();
    assert!(
        !rows.is_empty(),
        "parsed 0 error rows from docs/errors.md; check table format"
    );

    let mut seen_codes: std::vec::Vec<(u32, &'static str)> =
        std::vec::Vec::with_capacity(rows.len());
    let mut seen_names: std::vec::Vec<(&'static str, &'static str)> =
        std::vec::Vec::with_capacity(rows.len());

    for &(doc_code, doc_name, raw_row) in &rows {
        if let Some(&(_, prev_row)) = seen_codes.iter().find(|&&(c, _)| c == doc_code) {
            panic!(
                "duplicate code {doc_code} in docs/errors.md:\n  first:  {prev_row}\n  second: {raw_row}"
            );
        }
        seen_codes.push((doc_code, raw_row));

        if let Some(&(_, prev_row)) = seen_names.iter().find(|&&(n, _)| n == doc_name) {
            panic!(
                "duplicate variant `{doc_name}` in docs/errors.md:\n  first:  {prev_row}\n  second: {raw_row}"
            );
        }
        seen_names.push((doc_name, raw_row));

        let Some(&(_, variant)) = ALL_VARIANTS.iter().find(|&&(n, _)| n == doc_name) else {
            panic!(
                "unknown variant `{doc_name}` in docs/errors.md (not in variant_table.rs):\n  row: {raw_row}"
            );
        };
        let actual_code = variant as u32;
        assert_eq!(
            doc_code, actual_code,
            "code mismatch in docs/errors.md for `{doc_name}` (doc={doc_code}, source={actual_code}):\n  row: {raw_row}"
        );
    }

    for &(name, variant) in ALL_VARIANTS {
        let count = rows.iter().filter(|&&(_, n, _)| n == name).count();
        assert_eq!(
            count, 1,
            "variant `{name}` (code {}) must appear exactly once in docs/errors.md, found {count}",
            variant as u32
        );
    }
}
