use credence_errors::ContractError;

/// Wire-stable code regression tests.
///
/// Every variant's discriminant is locked here. A change to any wire code
/// is a breaking change for off-chain clients (indexers, dashboards, CLI)
/// and must never happen after deployment.
#[test]
fn test_error_code_wire_stability() {
    // Initialization (1-99)
    assert_eq!(ContractError::NotInitialized as u32, 1);
    assert_eq!(ContractError::AlreadyInitialized as u32, 2);

    // Authorization (100-199)
    assert_eq!(ContractError::NotAdmin as u32, 100);
    assert_eq!(ContractError::NotBondOwner as u32, 101);
    assert_eq!(ContractError::UnauthorizedAttester as u32, 102);
    assert_eq!(ContractError::NotOriginalAttester as u32, 103);
    assert_eq!(ContractError::NotSigner as u32, 104);
    assert_eq!(ContractError::UnauthorizedDepositor as u32, 105);
    assert_eq!(ContractError::ContractPaused as u32, 106);
    assert_eq!(ContractError::InvalidPauseAction as u32, 107);
    assert_eq!(ContractError::InsufficientSignatures as u32, 108);
    assert_eq!(ContractError::ZeroBytes32 as u32, 109);
    assert_eq!(ContractError::InvalidAdminAddress as u32, 110);
    assert_eq!(ContractError::AdminUnchanged as u32, 111);
    assert_eq!(ContractError::TimelockNotReady as u32, 112);
    assert_eq!(ContractError::AdminSuspended as u32, 113);
    assert_eq!(ContractError::BorrowFrozen as u32, 114);
    assert_eq!(ContractError::NoPendingAdmin as u32, 115);
    assert_eq!(ContractError::RoleNotHeldAtLedger as u32, 116);
    assert_eq!(ContractError::EmergencyDrainNotPermitted as u32, 117);
    assert_eq!(ContractError::TimestampInFuture as u32, 118);
    assert_eq!(ContractError::InvalidMaxPauseSigners as u32, 119);
    assert_eq!(ContractError::OutsideBusinessHours as u32, 120);
    assert_eq!(ContractError::LeaseScopeMismatch as u32, 121);
    assert_eq!(ContractError::LeaseExpired as u32, 122);
    assert_eq!(ContractError::CrossContractCallerMismatch as u32, 123);
    assert_eq!(ContractError::MigrationInProgress as u32, 124);
    assert_eq!(ContractError::MaxPauseSignersExceeded as u32, 125);
    assert_eq!(ContractError::LeaseSignerMismatch as u32, 126);
    assert_eq!(ContractError::RoleRequired as u32, 127);
    assert_eq!(ContractError::OperationExpired as u32, 128);
    assert_eq!(ContractError::UpgradeAuthorizationAlreadyExists as u32, 133);
    assert_eq!(ContractError::UpgradeAuthorizationNotFound as u32, 129);
    assert_eq!(ContractError::UpgradeSelfRoleNotAllowed as u32, 130);
    assert_eq!(ContractError::LastUpgradeAdmin as u32, 131);
    assert_eq!(ContractError::NotPendingUpgradeAdmin as u32, 132);
    assert_eq!(ContractError::GovernanceApproverMismatch as u32, 134);
    assert_eq!(ContractError::GovernanceApprovalExpired as u32, 135);
    assert_eq!(
        ContractError::GovernanceApprovalCategoryMismatch as u32,
        136
    );

    // Bond (200-299)
    assert_eq!(ContractError::BondNotFound as u32, 200);
    assert_eq!(ContractError::BondNotActive as u32, 201);
    assert_eq!(ContractError::InsufficientBalance as u32, 202);
    assert_eq!(ContractError::SlashExceedsBond as u32, 203);
    assert_eq!(ContractError::LockupNotExpired as u32, 204);
    assert_eq!(ContractError::NotRollingBond as u32, 205);
    assert_eq!(ContractError::WithdrawalAlreadyRequested as u32, 206);
    assert_eq!(ContractError::ReentrancyDetected as u32, 207);
    assert_eq!(ContractError::InvalidNonce as u32, 208);
    assert_eq!(ContractError::NegativeStake as u32, 209);
    assert_eq!(ContractError::EarlyExitConfigNotSet as u32, 210);
    assert_eq!(ContractError::InvalidPenaltyBps as u32, 211);
    assert_eq!(ContractError::LeverageExceeded as u32, 212);
    assert_eq!(ContractError::UnsupportedToken as u32, 213);
    assert_eq!(ContractError::InvalidBondAmount as u32, 214);
    assert_eq!(ContractError::AmountExplicitlyZero as u32, 215);
    assert_eq!(ContractError::InvalidBondDuration as u32, 216);
    assert_eq!(ContractError::InvalidNoticePeriod as u32, 217);
    assert_eq!(ContractError::BondAlreadyExists as u32, 218);
    assert_eq!(ContractError::OwnerMismatch as u32, 219);
    assert_eq!(ContractError::TargetMismatch as u32, 220);
    assert_eq!(ContractError::ContractIdMismatch as u32, 221);
    assert_eq!(ContractError::SignatureExpired as u32, 222);
    assert_eq!(ContractError::TreasuryNotConfigured as u32, 223);
    assert_eq!(ContractError::StorageCapReached as u32, 224);
    assert_eq!(ContractError::DomainMismatch as u32, 225);
    assert_eq!(ContractError::CursorOutOfRange as u32, 226);
    assert_eq!(ContractError::BatchTooLarge as u32, 227);
    assert_eq!(ContractError::EmptyBatch as u32, 228);
    assert_eq!(ContractError::UnsupportedDecimals as u32, 229);
    assert_eq!(ContractError::InvalidStringifiedBytes as u32, 230);
    assert_eq!(ContractError::UnauthorizedToken as u32, 231);
    assert_eq!(ContractError::DuplicateIdempotencyKey as u32, 232);
    assert_eq!(ContractError::InvariantViolation as u32, 233);
    assert_eq!(ContractError::InvalidCurrency as u32, 234);
    assert_eq!(ContractError::SnapshotGenerationMismatch as u32, 235);
    assert_eq!(ContractError::CooldownRequestAlreadyPending as u32, 236);
    assert_eq!(ContractError::CooldownRequestNotFound as u32, 237);
    assert_eq!(ContractError::CooldownPeriodNotElapsed as u32, 238);
    assert_eq!(ContractError::BytesTooLarge as u32, 239);
    assert_eq!(ContractError::NegativeAmount as u32, 240);
    assert_eq!(ContractError::InsufficientTokenAllowance as u32, 241);
    assert_eq!(ContractError::UnsupportedStellarNetwork as u32, 242);
    assert_eq!(ContractError::ClaimAlreadyProcessed as u32, 250);
    assert_eq!(ContractError::ClaimExpired as u32, 251);
    assert_eq!(ContractError::ClaimNotFound as u32, 252);
    assert_eq!(ContractError::NoPendingClaims as u32, 243);
    assert_eq!(ContractError::NoValidClaimsToProcess as u32, 244);
    assert_eq!(ContractError::BondAmountBelowMinimum as u32, 257);
    assert_eq!(ContractError::BondAmountExceedsMaximum as u32, 258);
    assert_eq!(ContractError::BondDurationTooShort as u32, 259);
    assert_eq!(ContractError::BondDurationTooLong as u32, 260);
    assert_eq!(ContractError::InvalidRecipient as u32, 261);
    assert_eq!(ContractError::UpgradeNotAuthorized as u32, 262);
    assert_eq!(ContractError::UpgradeAuthNotActive as u32, 263);
    assert_eq!(ContractError::UpgradeAuthExpired as u32, 264);
    assert_eq!(ContractError::UpgradeProposalNotPending as u32, 265);
    assert_eq!(ContractError::UpgradeProposalAlreadyApproved as u32, 266);
    assert_eq!(ContractError::UpgradeProposalNotApproved as u32, 245);
    assert_eq!(ContractError::UpgradeImplementationMismatch as u32, 246);
    assert_eq!(ContractError::ImplementationNotSet as u32, 247);
    assert_eq!(ContractError::SameImplementation as u32, 248);
    assert_eq!(ContractError::ParameterOutOfBounds as u32, 267);
    assert_eq!(ContractError::InvalidTokenAmount as u32, 249);
    assert_eq!(ContractError::InsufficientTokenAllowance as u32, 241);
    assert_eq!(ContractError::TokenTransferFailed as u32, 268);
    assert_eq!(ContractError::TokenApproveFailed as u32, 269);
    assert_eq!(ContractError::WithdrawalNotRequested as u32, 270);
    assert_eq!(ContractError::BondNotEligibleForLiquidation as u32, 271);
    assert_eq!(ContractError::SelfTransferNotAllowed as u32, 272);
    assert_eq!(ContractError::NoFeesToCollect as u32, 273);
    assert_eq!(ContractError::LockupAlreadyElapsed as u32, 274);
    assert_eq!(ContractError::InvalidEmergencyFeeBps as u32, 275);
    assert_eq!(ContractError::EmergencyConfigNotSet as u32, 276);
    assert_eq!(ContractError::EmergencyRecordNotFound as u32, 277);
    assert_eq!(ContractError::EmergencyTransitionNotFound as u32, 278);
    assert_eq!(ContractError::DrainRecordNotFound as u32, 279);
    assert_eq!(ContractError::InvalidFeeBps as u32, 253);
    assert_eq!(ContractError::SlashRecordNotFound as u32, 254);
    assert_eq!(ContractError::SameLedgerSlashBlocked as u32, 255);
    assert_eq!(ContractError::SameLedgerCooldownBlocked as u32, 256);

    // Attestation (300-399)
    assert_eq!(ContractError::DuplicateAttestation as u32, 300);
    assert_eq!(ContractError::AttestationNotFound as u32, 301);
    assert_eq!(ContractError::AttestationAlreadyRevoked as u32, 302);
    assert_eq!(ContractError::InvalidAttestationWeight as u32, 303);
    assert_eq!(ContractError::AttestationWeightExceedsMax as u32, 304);

    // Registry (400-499)
    assert_eq!(ContractError::IdentityAlreadyRegistered as u32, 400);
    assert_eq!(ContractError::BondContractAlreadyRegistered as u32, 401);
    assert_eq!(ContractError::IdentityNotRegistered as u32, 402);
    assert_eq!(ContractError::BondContractNotRegistered as u32, 403);
    assert_eq!(ContractError::AlreadyDeactivated as u32, 404);
    assert_eq!(ContractError::AlreadyActive as u32, 405);
    assert_eq!(ContractError::InvalidContractAddress as u32, 406);
    assert_eq!(ContractError::ContractCodeVerificationFailed as u32, 407);
    assert_eq!(ContractError::UnsupportedInterface as u32, 408);

    // Delegation (500-599)
    assert_eq!(ContractError::ExpiryInPast as u32, 500);
    assert_eq!(ContractError::DelegationNotFound as u32, 501);
    assert_eq!(ContractError::AlreadyRevoked as u32, 502);
    assert_eq!(ContractError::DelegationExpiryTooLong as u32, 503);
    assert_eq!(ContractError::UnknownScheme as u32, 504);
    assert_eq!(ContractError::VerifierAlreadyRegistered as u32, 505);
    assert_eq!(ContractError::VerifierNotRegistered as u32, 506);
    assert_eq!(ContractError::VerificationFailed as u32, 507);
    assert_eq!(ContractError::RevocationGraceExpired as u32, 508);
    assert_eq!(ContractError::DelegationNotExpired as u32, 509);
    assert_eq!(ContractError::PayloadTooOld as u32, 510);
    assert_eq!(ContractError::DelegationInactive as u32, 511);
    assert_eq!(ContractError::PromiseNotKept as u32, 512);
    assert_eq!(ContractError::StaleEpoch as u32, 513);
    assert_eq!(ContractError::StaleAdminEpoch as u32, 514);
    assert_eq!(ContractError::StaleSignerEpoch as u32, 515);

    // Treasury (600-699)
    assert_eq!(ContractError::AmountMustBePositive as u32, 600);
    assert_eq!(ContractError::ThresholdExceedsSigners as u32, 601);
    assert_eq!(ContractError::InsufficientTreasuryBalance as u32, 602);
    assert_eq!(ContractError::ProposalNotFound as u32, 603);
    assert_eq!(ContractError::ProposalAlreadyExecuted as u32, 604);
    assert_eq!(ContractError::InsufficientApprovals as u32, 605);
    assert_eq!(ContractError::InvalidFlashLoanCallback as u32, 606);
    assert_eq!(ContractError::FlashLoanRepaymentFailed as u32, 607);
    assert_eq!(ContractError::ProposalExpired as u32, 608);
    assert_eq!(ContractError::SlippageExceeded as u32, 609);
    assert_eq!(ContractError::TreasuryBeneficiaryMismatch as u32, 610);
    assert_eq!(ContractError::CorridorNotRegistered as u32, 611);
    assert_eq!(ContractError::TokenChangeWithBalance as u32, 612);
    assert_eq!(ContractError::SignatureNotFound as u32, 613);

    // Arithmetic (700-799)
    assert_eq!(ContractError::Overflow as u32, 700);
    assert_eq!(ContractError::Underflow as u32, 701);
    assert_eq!(ContractError::DivisionByZero as u32, 702);
    assert_eq!(ContractError::InvalidPercentSplit as u32, 703);
    assert_eq!(ContractError::InvalidPeriodCount as u32, 704);

    // Escrow (800-899)
    assert_eq!(ContractError::EscrowNotFound as u32, 800);
    assert_eq!(ContractError::EscrowNotReleasable as u32, 801);
    assert_eq!(ContractError::EscrowNotRefundable as u32, 802);
    assert_eq!(ContractError::EscrowNotExpired as u32, 803);
    assert_eq!(ContractError::RefundExceedsRemaining as u32, 804);
    assert_eq!(ContractError::InvalidEscrowExpiry as u32, 805);
    assert_eq!(ContractError::NotEscrowParty as u32, 806);
    assert_eq!(ContractError::EscrowAlreadyDisputed as u32, 807);
    assert_eq!(ContractError::EscrowNotDisputable as u32, 808);
    assert_eq!(ContractError::EscrowNotDisputed as u32, 809);
    assert_eq!(ContractError::ArbitrationNotResolved as u32, 810);
    assert_eq!(ContractError::ArbitrationTied as u32, 811);
    assert_eq!(ContractError::ArbitrationNoQuorum as u32, 812);
}
