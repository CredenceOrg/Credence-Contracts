use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum DisputeError {
    DisputeNotFound = 1,
    AlreadyClosed = 2,
    Unauthorized = 3,
    Paused = 4,
    /// The bound arbitration dispute has not reached a final `Resolved` ruling
    /// (still voting/resolving, cancelled, archived, or an inconsistent outcome).
    ArbitrationNotResolved = 5,
    /// The bound arbitration dispute ended in a tie, so there is no winning
    /// outcome to apply.
    ArbitrationTied = 6,
    /// The bound arbitration dispute ended without meeting quorum.
    ArbitrationNoQuorum = 7,
    /// The arbitration dispute does not exist in the given arbitration contract.
    ArbitrationDisputeNotFound = 8,
    /// The dispute creator is not the creator of the arbitration dispute.
    ArbitrationCreatorMismatch = 11,
    /// The `(arbitration_contract, arbitration_dispute_id)` pair is already
    /// bound to another dispute.
    ArbitrationAlreadyBound = 12,
    /// dispute ID counter overflow (bumped past u64::MAX).
    IdOverflow = 8,
    /// dispute ID collision (attempted to reuse an existing dispute key).
    IdCollision = 9,
}

