// This is an off-chain integration test binary, not deployed WASM. Issue #713
// disallows `format!`/`write!`/`writeln!`/`format_args!` in production contract
// code; integration tests aren't on chain, so we silence the lint locally.
#![allow(clippy::disallowed_macros)]

//! Storage-key fingerprint snapshot for `credence_delegation::DataKey`.
//!
//! Every `DataKey` variant encodes to a specific byte sequence that becomes the
//! literal ledger key for its entry. This test pins the XDR encoding of each
//! variant so that any change which would move a key — renaming a variant or
//! altering its field shape — fails CI instead of silently orphaning live
//! ledger entries on upgrade. See `docs/datakey-fingerprint.md`.
//!
//! Field values are fixed, deterministic placeholders: the fingerprint is about
//! the variant *tag and shape*, not the runtime data stored under it.

use credence_delegation::{DataKey, DelegationType};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::xdr::{FromXdr, ToXdr};
use soroban_sdk::{Address, Bytes, Env};

fn hex(bytes: &Bytes) -> String {
    use std::fmt::Write as _;
    let mut s = String::with_capacity(bytes.len() as usize * 2);
    for byte in bytes.iter() {
        let _ = write!(s, "{byte:02x}");
    }
    s
}

/// Encode every `DataKey` variant, in declaration order, to `(name, xdr-hex)`.
///
/// Placeholder field values are built from a fresh, deterministically-seeded
/// `Env`, so the two generated addresses are identical on every run.
fn fingerprints(env: &Env) -> Vec<(&'static str, String)> {
    let a = Address::generate(env);
    let b = Address::generate(env);
    let fp = |k: DataKey| hex(&k.to_xdr(env));

    vec![
        ("Admin", fp(DataKey::Admin)),
        ("Paused", fp(DataKey::Paused)),
        ("PauseSigner", fp(DataKey::PauseSigner(a.clone()))),
        ("PauseSignerCount", fp(DataKey::PauseSignerCount)),
        ("PauseThreshold", fp(DataKey::PauseThreshold)),
        ("PauseProposalCounter", fp(DataKey::PauseProposalCounter)),
        ("PauseProposal", fp(DataKey::PauseProposal(0))),
        ("PauseApproval", fp(DataKey::PauseApproval(0, a.clone()))),
        ("PauseApprovalCount", fp(DataKey::PauseApprovalCount(0))),
        (
            "Delegation",
            fp(DataKey::Delegation(
                a.clone(),
                b.clone(),
                DelegationType::Attestation,
            )),
        ),
        ("Nonce", fp(DataKey::Nonce(a.clone()))),
        ("Verifier", fp(DataKey::Verifier(0))),
        ("RevocationGracePeriod", fp(DataKey::RevocationGracePeriod)),
        (
            "OwnerDelegationCount",
            fp(DataKey::OwnerDelegationCount(a.clone())),
        ),
        (
            "OwnerDelegationAt",
            fp(DataKey::OwnerDelegationAt(a.clone(), 0)),
        ),
        ("PendingAdmin", fp(DataKey::PendingAdmin)),
    ]
}

fn render(fps: &[(&'static str, String)]) -> String {
    let mut out = String::new();
    for (name, hex) in fps {
        out.push_str(name);
        out.push_str(" = ");
        out.push_str(hex);
        out.push('\n');
    }
    out
}

/// The pinned snapshot. Regenerate intentionally (and review the diff!) only
/// when a key change is deliberate, by running this test with `--nocapture` and
/// copying the printed block here.
const EXPECTED: &str = "\
Admin = 0000001000000001000000010000000f0000000541646d696e000000
Paused = 0000001000000001000000010000000f000000065061757365640000
PauseSigner = 0000001000000001000000020000000f0000000b50617573655369676e65720000000012000000010000000000000000000000000000000000000000000000000000000000000001
PauseSignerCount = 0000001000000001000000010000000f0000001050617573655369676e6572436f756e74
PauseThreshold = 0000001000000001000000010000000f0000000e50617573655468726573686f6c640000
PauseProposalCounter = 0000001000000001000000010000000f00000014506175736550726f706f73616c436f756e746572
PauseProposal = 0000001000000001000000020000000f0000000d506175736550726f706f73616c000000000000050000000000000000
PauseApproval = 0000001000000001000000030000000f0000000d5061757365417070726f76616c00000000000005000000000000000000000012000000010000000000000000000000000000000000000000000000000000000000000001
PauseApprovalCount = 0000001000000001000000020000000f000000125061757365417070726f76616c436f756e740000000000050000000000000000
Delegation = 0000001000000001000000040000000f0000000a44656c65676174696f6e000000000012000000010000000000000000000000000000000000000000000000000000000000000001000000120000000100000000000000000000000000000000000000000000000000000000000000020000001000000001000000010000000f0000000b4174746573746174696f6e00
Nonce = 0000001000000001000000020000000f000000054e6f6e636500000000000012000000010000000000000000000000000000000000000000000000000000000000000001
Verifier = 0000001000000001000000020000000f0000000856657269666965720000000300000000
RevocationGracePeriod = 0000001000000001000000010000000f000000155265766f636174696f6e4772616365506572696f64000000
OwnerDelegationCount = 00000010000000020000000f000000144f776e657244656c65676174696f6e436f756e7400000012000000010000000000000000000000000000000000000000000000000000000000000001
OwnerDelegationAt = 00000010000000030000000f000000114f776e657244656c65676174696f6e4174000000000000120000000100000000000000000000000000000000000000000000000000000000000000010000000300000000
PendingAdmin = 0000001000000001000000010000000f0000000c50656e64696e6741646d696e
";

#[test]
fn datakey_fingerprints_are_pinned() {
    let env = Env::default();
    let actual = render(&fingerprints(&env));
    // Printed so an intentional change can be copied back into EXPECTED.
    println!("---- DataKey fingerprints ----\n{actual}------------------------------");
    assert_eq!(
        actual, EXPECTED,
        "A DataKey encoding changed — a storage key moved and existing ledger \
         entries would be orphaned. If this change is intentional, review the \
         diff and update EXPECTED. See docs/datakey-fingerprint.md."
    );
}

/// Sanity: no two variants share a fingerprint (which would alias their storage).
#[test]
fn datakey_fingerprints_are_unique() {
    let env = Env::default();
    let fps = fingerprints(&env);
    for i in 0..fps.len() {
        for j in (i + 1)..fps.len() {
            assert_ne!(
                fps[i].1, fps[j].1,
                "{} and {} encode to the same storage key",
                fps[i].0, fps[j].0
            );
        }
    }
}

#[test]
fn previous_snapshot_deserialises_with_new_spec() {
    let env = Env::default();
    for line in EXPECTED.lines() {
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(" = ").collect();
        if parts.len() != 2 {
            continue;
        }
        let hex_str = parts[1];

        let bytes_vec: Vec<u8> = (0..hex_str.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex_str[i..i + 2], 16).unwrap())
            .collect();

        let bytes = Bytes::from_slice(&env, &bytes_vec);
        let _ = DataKey::from_xdr(&env, &bytes)
            .expect("Failed to deserialize DataKey from snapshot hex");
    }
}
