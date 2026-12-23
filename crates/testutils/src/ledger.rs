use soroban_sdk::{testutils::Ledger, Env};

/// Sets the ledger timestamp to an absolute value.
pub fn set_timestamp(env: &Env, timestamp: u64) {
    env.ledger().with_mut(|ledger| ledger.timestamp = timestamp);
}

/// Advances the ledger timestamp by a number of seconds.
pub fn advance_time(env: &Env, seconds: u64) {
    env.ledger().with_mut(|ledger| {
        ledger.timestamp = ledger
            .timestamp
            .checked_add(seconds)
            .expect("ledger timestamp overflow");
    });
}

/// Advances the ledger sequence number by a number of ledgers.
pub fn advance_ledgers(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|ledger| {
        ledger.sequence_number = ledger
            .sequence_number
            .checked_add(ledgers)
            .expect("ledger sequence overflow");
    });
}

/// Sets the ledger sequence number to an absolute value.
pub fn set_sequence(env: &Env, sequence: u32) {
    env.ledger()
        .with_mut(|ledger| ledger.sequence_number = sequence);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_timestamp_updates_ledger_timestamp() {
        let env = Env::default();
        set_timestamp(&env, 1234);
        assert_eq!(env.ledger().timestamp(), 1234);
    }

    #[test]
    fn advance_time_increments_ledger_timestamp() {
        let env = Env::default();
        set_timestamp(&env, 100);
        advance_time(&env, 25);
        assert_eq!(env.ledger().timestamp(), 125);
    }

    #[test]
    fn advance_ledgers_increments_sequence_number() {
        let env = Env::default();
        set_sequence(&env, 10);
        advance_ledgers(&env, 5);
        assert_eq!(env.ledger().sequence(), 15);
    }

    #[test]
    fn set_sequence_updates_ledger_sequence_number() {
        let env = Env::default();
        set_sequence(&env, 123);
        assert_eq!(env.ledger().sequence(), 123);
    }
}
