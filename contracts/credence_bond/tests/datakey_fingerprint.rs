// This is an off-chain integration test binary, not deployed WASM. Issue #713
// disallows `format!`/`write!`/`writeln!`/`format_args!` in production contract
// code; integration tests aren't on chain, so we silence the lint locally.
#![allow(clippy::disallowed_macros)]

//! Storage-key fingerprint snapshot for `credence_bond::DataKey`,
//! `credence_bond::UpgradeKey`, and the liquidation scanner's `ScanKey`.
//!
//! Every `DataKey` variant encodes to a specific byte sequence that becomes the
//! literal ledger key for its entry. This test pins the XDR encoding of each
//! variant so that any change which would move a key — renaming a variant or
//! altering its field shape — fails CI instead of silently orphaning live
//! ledger entries on upgrade.
//!
//! Field values are fixed, deterministic placeholders: the fingerprint is about
//! the variant *tag and shape*, not the runtime data stored under it.

use credence_bond::liquidation_scanner::ScanKey;
use credence_bond::{DataKey, UpgradeKey};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::xdr::{FromXdr, ToXdr};
use soroban_sdk::{Address, Bytes, Env};

fn hex(bytes: &Bytes) -> String {
    let mut s = String::with_capacity(bytes.len() as usize * 2);
    for byte in bytes.iter() {
        s.push_str(&format!("{byte:02x}"));
    }
    s
}

/// Encode every `DataKey` variant, in declaration order, to `(name, xdr-hex)`.
///
/// Placeholder field values are built from a fresh, deterministically-seeded
/// `Env`, so the two generated addresses are identical on every run.
fn data_key_fingerprints(env: &Env) -> Vec<(&'static str, String)> {
    let a = Address::generate(env);
    let fp = |k: DataKey| hex(&k.to_xdr(env));

    vec![
        ("Admin", fp(DataKey::Admin)),
        ("Bond", fp(DataKey::Bond(a.clone()))),
        ("Attester", fp(DataKey::Attester(a.clone()))),
        ("Attestation", fp(DataKey::Attestation(0))),
        ("AttestationCounter", fp(DataKey::AttestationCounter)),
        (
            "SubjectAttestations",
            fp(DataKey::SubjectAttestations(a.clone())),
        ),
        (
            "SubjectAttestationCount",
            fp(DataKey::SubjectAttestationCount(a.clone())),
        ),
        ("Nonce", fp(DataKey::Nonce(a.clone()))),
        ("AttesterStake", fp(DataKey::AttesterStake(a.clone()))),
        ("WeightConfig", fp(DataKey::WeightConfig)),
        ("EarlyExitConfig", fp(DataKey::EarlyExitConfig)),
        ("GraceWindow", fp(DataKey::GraceWindow)),
        ("BondToken", fp(DataKey::BondToken)),
        ("TierThresholds", fp(DataKey::TierThresholds)),
        (
            "LastCollateralIncreaseLedger",
            fp(DataKey::LastCollateralIncreaseLedger),
        ),
        ("PendingClaims", fp(DataKey::PendingClaims(a.clone()))),
        ("ClaimableAmount", fp(DataKey::ClaimableAmount(a.clone()))),
        ("ClaimCounter", fp(DataKey::ClaimCounter)),
        ("ClaimById", fp(DataKey::ClaimById(0))),
        ("Upgrade", fp(DataKey::Upgrade(UpgradeKey::Admin))),
        ("LiquidationTreasury", fp(DataKey::LiquidationTreasury)),
        ("Liquidated", fp(DataKey::Liquidated(a.clone()))),
        ("SlashTreasury", fp(DataKey::SlashTreasury)),
        ("EvidenceCounter", fp(DataKey::EvidenceCounter)),
        ("Evidence", fp(DataKey::Evidence(0))),
        ("ProposalEvidence", fp(DataKey::ProposalEvidence(0))),
        ("HashExists", fp(DataKey::HashExists(soroban_sdk::String::from_str(env, "test")))),
        ("GovernanceProposal", fp(DataKey::GovernanceProposal(0))),
        (
            "GovernanceVote",
            fp(DataKey::GovernanceVote(0, a.clone())),
        ),
        ("GovernanceGovernors", fp(DataKey::GovernanceGovernors)),
        ("GovernanceQuorumBps", fp(DataKey::GovernanceQuorumBps)),
        (
            "GovernanceMinGovernors",
            fp(DataKey::GovernanceMinGovernors),
        ),
        (
            "GovernanceDelegate",
            fp(DataKey::GovernanceDelegate(a.clone())),
        ),
        (
            "GovernanceNextProposalId",
            fp(DataKey::GovernanceNextProposalId),
        ),
        (
            "GovernanceRequiredForSlash",
            fp(DataKey::GovernanceRequiredForSlash),
        ),
    ]
}

/// Encode every `UpgradeKey` variant, in declaration order, to `(name, xdr-hex)`.
fn upgrade_key_fingerprints(env: &Env) -> Vec<(&'static str, String)> {
    let a = Address::generate(env);
    let fp = |k: UpgradeKey| hex(&k.to_xdr(env));

    vec![
        ("UpgradeAuth", fp(UpgradeKey::Auth(a.clone()))),
        ("AuthorizedUpgraders", fp(UpgradeKey::AuthorizedUpgraders)),
        ("Implementation", fp(UpgradeKey::Implementation)),
        ("UpgradeAdmin", fp(UpgradeKey::Admin)),
        ("PendingUpgradeAdmin", fp(UpgradeKey::PndgUpgrAdmin)),
        ("UpgradeProposal", fp(UpgradeKey::Proposal(0))),
        ("NextProposalId", fp(UpgradeKey::NextProposalId)),
        ("UpgradeHistory", fp(UpgradeKey::History)),
    ]
}

fn scan_key_fingerprints(env: &Env) -> Vec<(&'static str, String)> {
    let a = Address::generate(env);
    let fp = |k: ScanKey| hex(&k.to_xdr(env));

    vec![
        ("BondHolderRegistry", fp(ScanKey::BondHolderRegistry)),
        ("BondHolderActive", fp(ScanKey::BondHolderActive(a.clone()))),
        ("KeeperCursor", fp(ScanKey::KeeperCursor(a.clone()))),
        ("RegistrySize", fp(ScanKey::RegistrySize)),
        ("RegistryGeneration", fp(ScanKey::RegistryGeneration)),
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
const EXPECTED_DATA_KEYS: &str = "\
Admin = 0000001000000001000000010000000f0000000541646d696e000000
Bond = 0000001000000001000000020000000f00000004426f6e6400000012000000010000000000000000000000000000000000000000000000000000000000000001
Attester = 0000001000000001000000020000000f00000008417474657374657200000012000000010000000000000000000000000000000000000000000000000000000000000001
Attestation = 0000001000000001000000020000000f0000000b4174746573746174696f6e00000000050000000000000000
AttestationCounter = 0000001000000001000000010000000f000000124174746573746174696f6e436f756e7465720000
SubjectAttestations = 0000001000000001000000020000000f000000135375626a6563744174746573746174696f6e730000000012000000010000000000000000000000000000000000000000000000000000000000000001
SubjectAttestationCount = 0000001000000001000000020000000f000000175375626a6563744174746573746174696f6e436f756e740000000012000000010000000000000000000000000000000000000000000000000000000000000001
Nonce = 0000001000000001000000020000000f000000054e6f6e636500000000000012000000010000000000000000000000000000000000000000000000000000000000000001
AttesterStake = 0000001000000001000000020000000f0000000d41747465737465725374616b6500000000000012000000010000000000000000000000000000000000000000000000000000000000000001
WeightConfig = 0000001000000001000000010000000f0000000c576569676874436f6e666967
EarlyExitConfig = 0000001000000001000000010000000f0000000f4561726c7945786974436f6e66696700
GraceWindow = 0000001000000001000000010000000f0000000b477261636557696e646f7700
BondToken = 0000001000000001000000010000000f00000009426f6e64546f6b656e000000
TierThresholds = 0000001000000001000000010000000f0000000e546965725468726573686f6c64730000
LastCollateralIncreaseLedger = 0000001000000001000000010000000f0000001c4c617374436f6c6c61746572616c496e6372656173654c6564676572
PendingClaims = 0000001000000001000000020000000f0000000d50656e64696e67436c61696d7300000000000012000000010000000000000000000000000000000000000000000000000000000000000001
ClaimableAmount = 0000001000000001000000020000000f0000000f436c61696d61626c65416d6f756e740000000012000000010000000000000000000000000000000000000000000000000000000000000001
ClaimCounter = 0000001000000001000000010000000f0000000c436c61696d436f756e746572
ClaimById = 0000001000000001000000020000000f00000009436c61696d42794964000000000000050000000000000000
Upgrade = 0000001000000001000000020000000f0000000755706772616465000000001000000001000000010000000f0000000541646d696e000000
LiquidationTreasury = 0000001000000001000000010000000f000000134c69717569646174696f6e547265617375727900
Liquidated = 0000001000000001000000020000000f0000000a4c697175696461746564000000000012000000010000000000000000000000000000000000000000000000000000000000000001
SlashTreasury = 0000001000000001000000010000000f0000000d536c6173685472656173757279000000
EvidenceCounter = 0000001000000001000000010000000f0000000f45766964656e6365436f756e74657200
Evidence = 0000001000000001000000020000000f0000000845766964656e6365000000050000000000000000
ProposalEvidence = 0000001000000001000000020000000f0000001050726f706f73616c45766964656e6365000000050000000000000000
HashExists = 0000001000000001000000020000000f0000000a4861736845786973747300000000000e0000000474657374
GovernanceProposal = 0000001000000001000000020000000f00000012476f7665726e616e636550726f706f73616c0000000000050000000000000000
GovernanceVote = 0000001000000001000000030000000f0000000e476f7665726e616e6365566f7465000000000005000000000000000000000012000000010000000000000000000000000000000000000000000000000000000000000001
GovernanceGovernors = 0000001000000001000000010000000f00000013476f7665726e616e6365476f7665726e6f727300
GovernanceQuorumBps = 0000001000000001000000010000000f00000013476f7665726e616e636551756f72756d42707300
GovernanceMinGovernors = 0000001000000001000000010000000f00000016476f7665726e616e63654d696e476f7665726e6f72730000
GovernanceDelegate = 0000001000000001000000020000000f00000012476f7665726e616e636544656c6567617465000000000012000000010000000000000000000000000000000000000000000000000000000000000001
GovernanceNextProposalId = 0000001000000001000000010000000f00000018476f7665726e616e63654e65787450726f706f73616c4964
GovernanceRequiredForSlash = 0000001000000001000000010000000f0000001a476f7665726e616e63655265717569726564466f72536c6173680000
";

const EXPECTED_UPGRADE_KEYS: &str = "\
UpgradeAuth = 0000001000000001000000020000000f000000044175746800000012000000010000000000000000000000000000000000000000000000000000000000000002
AuthorizedUpgraders = 0000001000000001000000010000000f00000013417574686f72697a656455706772616465727300
Implementation = 0000001000000001000000010000000f0000000e496d706c656d656e746174696f6e0000
UpgradeAdmin = 0000001000000001000000010000000f0000000541646d696e000000
PendingUpgradeAdmin = 0000001000000001000000010000000f0000000d506e64675570677241646d696e000000
UpgradeProposal = 0000001000000001000000020000000f0000000850726f706f73616c000000050000000000000000
NextProposalId = 0000001000000001000000010000000f0000000e4e65787450726f706f73616c49640000
UpgradeHistory = 0000001000000001000000010000000f00000007486973746f727900
";

const EXPECTED_SCAN_KEYS: &str = "\
BondHolderRegistry = 0000001000000001000000010000000f00000012426f6e64486f6c64657252656769737472790000
BondHolderActive = 0000001000000001000000020000000f00000010426f6e64486f6c64657241637469766500000012000000010000000000000000000000000000000000000000000000000000000000000001
KeeperCursor = 0000001000000001000000020000000f0000000c4b6565706572437572736f7200000012000000010000000000000000000000000000000000000000000000000000000000000001
RegistrySize = 0000001000000001000000010000000f0000000c526567697374727953697a65
RegistryGeneration = 0000001000000001000000010000000f00000012526567697374727947656e65726174696f6e0000
";

#[test]
fn datakey_fingerprints_are_pinned() {
    let env = Env::default();
    let actual_data_keys = render(&data_key_fingerprints(&env));
    let actual_upgrade_keys = render(&upgrade_key_fingerprints(&env));
    let actual_scan_keys = render(&scan_key_fingerprints(&Env::default()));
    // Printed so an intentional change can be copied back into EXPECTED.
    println!("---- DataKey fingerprints ----\n{actual_data_keys}------------------------------");
    println!(
        "---- UpgradeKey fingerprints ----\n{actual_upgrade_keys}------------------------------"
    );
    println!("---- ScanKey fingerprints ----\n{actual_scan_keys}------------------------------");
    assert_eq!(
        actual_data_keys, EXPECTED_DATA_KEYS,
        "A DataKey encoding changed — a storage key moved and existing ledger \
         entries would be orphaned. If this change is intentional, review the \
         diff and update EXPECTED_DATA_KEYS."
    );
    assert_eq!(
        actual_upgrade_keys, EXPECTED_UPGRADE_KEYS,
        "An UpgradeKey encoding changed — a storage key moved and existing ledger \
         entries would be orphaned. If this change is intentional, review the \
         diff and update EXPECTED_UPGRADE_KEYS."
    );
    assert_eq!(
        actual_scan_keys, EXPECTED_SCAN_KEYS,
        "A liquidation ScanKey encoding changed — a scanner storage key moved. \
         If this change is intentional, review the diff and update EXPECTED_SCAN_KEYS."
    );
}

/// Sanity: no two variants share a fingerprint (which would alias their storage).
#[test]
fn datakey_fingerprints_are_unique() {
    let env = Env::default();
    let fps = data_key_fingerprints(&env);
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

/// Sanity: no two UpgradeKey variants share a fingerprint (which would alias their storage).
#[test]
fn upgrade_key_fingerprints_are_unique() {
    let env = Env::default();
    let fps = upgrade_key_fingerprints(&env);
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
fn scan_key_fingerprints_are_unique() {
    let fps = scan_key_fingerprints(&Env::default());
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

    // Test DataKey
    for line in EXPECTED_DATA_KEYS.lines() {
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

    // Test UpgradeKey
    for line in EXPECTED_UPGRADE_KEYS.lines() {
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
        let _ = UpgradeKey::from_xdr(&env, &bytes)
            .expect("Failed to deserialize UpgradeKey from snapshot hex");
    }

    // Test liquidation scanner storage keys.
    for line in EXPECTED_SCAN_KEYS.lines() {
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
        let _ = ScanKey::from_xdr(&env, &bytes)
            .expect("Failed to deserialize ScanKey from snapshot hex");
    }
}
