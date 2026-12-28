#![no_std]
#![deny(clippy::float_arithmetic)]
// Production builds deny diagnostic string-formatting macros; tests may use them.
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

pub mod pausable;
pub mod receiver;
pub mod treasury;

pub use credence_errors::is_expired;
pub use treasury::*;

#[cfg(test)]
mod test_access_control;

#[cfg(test)]
mod test_treasury;

#[cfg(test)]
mod test_pausable;

#[cfg(test)]
mod test_flash_loan;

#[cfg(test)]
mod test_withdrawal_guardrails;

#[cfg(test)]
mod test_slippage_adversarial;

#[cfg(test)]
mod test_proportional_deduction;

#[cfg(test)]
mod test_pause_withdrawal_lifecycle;

#[cfg(test)]
mod test_per_source_reconciliation;

#[cfg(test)]
mod test_events_schema;

#[cfg(test)]
mod test_admin_transfer;

#[cfg(test)]
mod test_corridor_settlement;

#[cfg(test)]
mod test_accounting_reconciliation;

#[cfg(test)]
mod test_treasury_token_delta;

#[cfg(test)]
mod test_withdrawal_recovery_guardrails;

#[cfg(test)]
mod proptest_invariants;

#[cfg(test)]
mod test_reentrancy;
