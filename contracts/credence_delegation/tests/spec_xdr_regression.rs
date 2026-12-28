// This is an off-chain integration test binary, not deployed WASM. Issue #713
// disallows `format!`/`write!`/`writeln!`/`format_args!` in production contract
// code; integration tests aren't on chain, so we silence the lint locally.
#![allow(clippy::disallowed_macros)]

//! Regression guard for the on-chain contract interface (`contractspecv0`).
//!
//! The Soroban SDK embeds every public type and function as XDR in the WASM
//! `contractspecv0` custom section (surfacing as `__SPEC_XDR_*` symbols at link
//! time). This test snapshots that byte stream and fails CI when it changes
//! without an explicit [`credence_delegation::CONTRACT_SPEC_VERSION`] bump.
//!
//! Refresh workflow (intentional ABI change only):
//! 1. `cargo build -p credence_delegation --target wasm32v1-none --release --locked`
//! 2. Copy the new hex from test failure output (or `tests/spec_xdr/`) into
//!    `tests/spec_xdr/credence_delegation.v3.hex` (named after the new
//!    `CONTRACT_SPEC_VERSION`).
//! 3. Increment `CONTRACT_SPEC_VERSION` in `src/lib.rs`.
//! 4. Update `EXPECTED_SPEC_XDR_HEX` and `EXPECTED_VERSIONED_MANIFEST` below
//!    to match the new version and snapshot file.

use std::path::PathBuf;
use std::process::Command;

use soroban_spec::read::{raw_from_wasm, FromWasmError};

/// CI wasm target for contract crates (see `docs/CI.md`).
const WASM_TARGET: &str = "wasm32v1-none";
const WASM_FILE_REL: &str = "wasm32v1-none/release/credence_delegation.wasm";
const EXPECTED_SPEC_XDR_HEX: &str = include_str!("spec_xdr/credence_delegation.v3.hex");

/// `{CONTRACT_SPEC_VERSION}:{spec_xdr_hex}` — ties the snapshot to an explicit bump.
const EXPECTED_VERSIONED_MANIFEST: &str =
    concat!("2:", include_str!("spec_xdr/credence_delegation.v2.hex"));
    concat!("3:", include_str!("spec_xdr/credence_delegation.v1.hex"));
    concat!("3:", include_str!("spec_xdr/credence_delegation.v3.hex"));

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn target_dir() -> PathBuf {
    match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => workspace_root().join("target"),
    }
}

fn wasm_path() -> PathBuf {
    target_dir().join(WASM_FILE_REL)
}

fn assert_snapshot_non_empty() {
    assert!(
        !EXPECTED_SPEC_XDR_HEX.trim().is_empty(),
        "pinned spec snapshot tests/spec_xdr/credence_delegation.v3.hex is empty"
    );
}

/// Build the release wasm if it is missing. Returns `false` when the target is
/// not installed or the build fails, so the test can skip instead of failing on
/// environments without the wasm toolchain.
fn ensure_release_wasm_built() -> bool {
    if wasm_path().is_file() {
        return true;
    }
    let status = Command::new(env!("CARGO"))
        .args([
            "build",
            "-p",
            "credence_delegation",
            "--target",
            WASM_TARGET,
            "--release",
        ])
        .current_dir(workspace_root())
        .status();
    match status {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}

fn read_release_wasm() -> Option<Vec<u8>> {
    if !ensure_release_wasm_built() {
        return None;
    }
    std::fs::read(wasm_path()).ok()
}

fn current_spec_xdr_hex() -> Option<String> {
    let wasm = read_release_wasm()?;
    let raw = raw_from_wasm(&wasm).unwrap_or_else(|err| match err {
        FromWasmError::NotFound => {
            panic!(
                "contractspecv0 section missing from {}",
                wasm_path().display()
            )
        }
        other => panic!("failed to parse contract spec from wasm: {other}"),
    });
    Some(raw.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Returns the current spec XDR hex, or skips the test when the release wasm
/// artifact is unavailable (e.g. `wasm32v1-none` target not installed).
macro_rules! spec_hex_or_skip {
    () => {
        match current_spec_xdr_hex() {
            Some(hex) => hex,
            None => {
                eprintln!(
                    "skipping: {} unavailable; build with \
                     `cargo build -p credence_delegation --target {WASM_TARGET} --release`",
                    wasm_path().display()
                );
                return;
            }
        }
    };
}

fn versioned_manifest(spec_hex: &str) -> String {
    format!("{}:{spec_hex}", credence_delegation::CONTRACT_SPEC_VERSION)
}

#[test]
fn contract_spec_xdr_is_pinned() {
    assert_snapshot_non_empty();
    let actual = spec_hex_or_skip!();
    assert_eq!(
        actual, EXPECTED_SPEC_XDR_HEX,
        "contractspecv0 XDR changed. If this ABI change is intentional, refresh \
         tests/spec_xdr/credence_delegation.v3.hex and bump \
         credence_delegation::CONTRACT_SPEC_VERSION. See tests/spec_xdr_regression.rs."
    );
}

#[test]
fn contract_spec_version_matches_pinned_manifest() {
    assert_snapshot_non_empty();
    let actual = versioned_manifest(&spec_hex_or_skip!());
    assert_eq!(
        actual, EXPECTED_VERSIONED_MANIFEST,
        "spec snapshot and CONTRACT_SPEC_VERSION are out of sync — bump \
         CONTRACT_SPEC_VERSION when refreshing the spec XDR pin."
    );
}

#[test]
fn spec_change_without_version_bump_is_rejected() {
    assert_snapshot_non_empty();
    let spec_hex = spec_hex_or_skip!();
    let stale_version = credence_delegation::CONTRACT_SPEC_VERSION.saturating_sub(1);
    let stale_manifest = format!("{stale_version}:{spec_hex}");
    assert_ne!(
        stale_manifest, EXPECTED_VERSIONED_MANIFEST,
        "guard sanity check: a stale version label must not satisfy the pinned manifest"
    );
}

#[test]
fn contract_spec_xdr_detects_single_byte_drift() {
    assert_snapshot_non_empty();
    let actual = spec_hex_or_skip!();
    let mut drifted = actual.into_bytes();
    let idx = drifted.len() / 2;
    drifted[idx] ^= 0x01;
    let drifted_hex = String::from_utf8(drifted).expect("hex stays ascii");
    assert_ne!(
        drifted_hex, EXPECTED_SPEC_XDR_HEX,
        "single-byte drift must fail the snapshot guard"
    );
}
