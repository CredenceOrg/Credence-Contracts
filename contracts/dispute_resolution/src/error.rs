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
    ArbitrationCreatorMismatch = 9,
    /// The `(arbitration_contract, arbitration_dispute_id)` pair is already
    /// bound to another dispute.
    ArbitrationAlreadyBound = 10,
    /// The dispute ID counter would overflow past `u64::MAX`.
    IdOverflow = 11,
    /// The next dispute ID already has a dispute stored under it.
    IdCollision = 12,
    /// Pagination cursor is greater than or equal to the indexed dispute count.
    CursorOutOfRange = 13,
}

