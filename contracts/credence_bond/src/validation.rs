//! Bond Amount Validation Module
//!
//! Provides validation functions for bond amounts to ensure they fall within acceptable ranges.
//! This module centralizes the validation logic for minimum and maximum bond amounts.
//!
//! # Important: Decimal Normalization
//! All validation constants are expressed in **normalized 18-decimal format**.
//! The bond contract normalizes all token amounts to 18 decimals before validation,
//! ensuring consistent behavior across tokens with different decimal places.

#![allow(dead_code)]

use crate::{normalization, token_integration};
use credence_errors::ContractError;
use soroban_sdk::{panic_with_error, Address, Bytes, Env, String, Vec};

/// Maximum accepted length, in bytes, of a raw caller-supplied `Bytes` value
/// checked via [`require_finite_bytes`] (e.g. idempotency salts).
///
/// # Threat model
/// Entrypoints such as `slash_bond` and `collect_fees` accept a caller-chosen
/// `idempotency_salt: Bytes` with no prior bound. That salt is concatenated
/// into a buffer and SHA-256 hashed, then the hash is written to persistent
/// storage on every call. Without a length cap, a caller can submit an
/// arbitrarily large `Bytes` argument, forcing the contract to pay unbounded
/// hashing/memory cost on a hot admin path and inflating the size of the
/// transaction envelope needed to trigger it. This is a resource-exhaustion /
/// griefing vector against the contract's own CPU and memory budget, not a
/// funds-safety bug by itself — but it's exactly the kind of unchecked input
/// boundary an external auditor flags, since nothing downstream re-validates
/// the salt's size before it's hashed and persisted.
///
/// 512 bytes is generous headroom over any legitimate idempotency salt
/// (typically a UUID or short nonce, well under 64 bytes) while still being
/// a small, predictable bound on hashing cost.
pub const MAX_FINITE_BYTES_LENGTH: u32 = 512;

/// Reject a caller-supplied `Bytes` value that exceeds `max` bytes.
///
/// Intended to be called at the entrypoint boundary, before the value is
/// used in hashing, storage, or passed to another contract, so that
/// oversized input is rejected cheaply instead of paying its cost first.
///
/// # Panics
/// * `ContractError::BytesTooLarge` if `value.len() > max`.
pub fn require_finite_bytes(e: &Env, value: &Bytes, max: u32) {
    if value.len() > max {
        panic_with_error!(e, ContractError::BytesTooLarge);
    }
}

/// Maximum accepted length of a hex/base64 byte string before decoding.
///
/// The bound matches the contract's existing maximum attestation payload size
/// and keeps validation cost and stack usage predictable.
pub const MAX_STRINGIFIED_BYTES_LENGTH: u32 = 4_096;

/// Verify that `value` is a bounded, strictly decodable hex or base64 string.
///
/// Hex input must contain an even number of ASCII hexadecimal digits. Base64
/// input uses the RFC 4648 standard alphabet, accepts canonical padded or
/// unpadded form, and rejects non-zero trailing bits.
///
/// Rejecting malformed input before it reaches storage or downstream decoders
/// prevents attackers from injecting opaque values that different consumers
/// may parse inconsistently or fail to parse at all.
pub fn verify_stringified_bytes(value: &String) -> Result<(), ContractError> {
    let len = value.len();
    if len > MAX_STRINGIFIED_BYTES_LENGTH {
        return Err(ContractError::InvalidStringifiedBytes);
    }

    let len = len as usize;
    let mut buffer = [0_u8; MAX_STRINGIFIED_BYTES_LENGTH as usize];
    let encoded = buffer
        .get_mut(..len)
        .ok_or(ContractError::InvalidStringifiedBytes)?;
    value.copy_into_slice(encoded);

    if is_hex(encoded) || is_base64(encoded) {
        Ok(())
    } else {
        Err(ContractError::InvalidStringifiedBytes)
    }
}

fn is_hex(encoded: &[u8]) -> bool {
    encoded.len().is_multiple_of(2) && encoded.iter().all(u8::is_ascii_hexdigit)
}

fn is_base64(encoded: &[u8]) -> bool {
    let mut data_len = 0_usize;
    let mut padding_len = 0_usize;
    let mut padding_started = false;
    let mut last_value = 0_u8;

    for byte in encoded.iter().copied() {
        if byte == b'=' {
            padding_started = true;
            padding_len += 1;
            continue;
        }

        if padding_started {
            return false;
        }

        let Some(value) = base64_value(byte) else {
            return false;
        };
        last_value = value;
        data_len += 1;
    }

    let remainder = data_len % 4;
    match padding_len {
        0 => match remainder {
            0 => true,
            2 => last_value & 0x0f == 0,
            3 => last_value & 0x03 == 0,
            _ => false,
        },
        1 => encoded.len().is_multiple_of(4) && remainder == 3 && last_value & 0x03 == 0,
        2 => encoded.len().is_multiple_of(4) && remainder == 2 && last_value & 0x0f == 0,
        _ => false,
    }
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte.wrapping_sub(b'A')),
        b'a'..=b'z' => Some(byte.wrapping_sub(b'a').wrapping_add(26)),
        b'0'..=b'9' => Some(byte.wrapping_sub(b'0').wrapping_add(52)),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

// ─── Address Validation ─────────────────────────────────────────────────────

/// Validates that a recipient address is valid for token transfers.
///
/// # Arguments
/// * `e` - Soroban environment, used to abort with a typed `ContractError`
/// * `recipient` - The address to validate
/// * `contract` - The contract's own address (to prevent self-transfers)
///
/// # Panics
/// * `ContractError::InvalidRecipient` if recipient equals the contract
///
/// # Security Note
/// Transferring tokens to an invalid or inappropriate recipient can result in
/// permanent loss of tokens. This validation provides defense-in-depth by:
///
/// 1. Preventing self-transfers (contract sending to itself) which could
///    cause accounting inconsistencies or reentrancy issues.
/// 2. Documenting the requirement that all recipients must be validated.
///
/// Note: Unlike Ethereum, Soroban does not have a "zero address" concept.
/// Addresses in Soroban are validated by the framework through the auth system.
/// The primary validation is that recipients should be able to receive tokens.
/// This function provides explicit checking at transfer call sites.
#[allow(dead_code)]
pub fn validate_recipient(e: &Env, recipient: &Address, contract: &Address) {
    // Prevent self-transfers: the contract should not transfer tokens to itself
    // as this could cause accounting issues or be a sign of a logic error.
    if recipient == contract {
        panic_with_error!(e, ContractError::InvalidRecipient);
    }

    // Note: In Soroban, addresses are validated through the auth system.
    // We don't need to check for "zero address" as that concept doesn't exist.
    // The require_auth() calls in the calling code provide the primary validation.
}

// ─── Stringified-Bytes Validation ───────────────────────────────────────────

/// Maximum allowed length (in bytes) for a stringified-bytes value.
///
/// A 512-byte ceiling comfortably covers the longest real-world hash
/// representations that the contract accepts (e.g. a 128-character hex
/// SHA-512 digest, IPFS CIDs, URIs), while keeping ledger writes bounded.
pub const MAX_STRINGIFIED_BYTES_LEN: u32 = 512;

/// Validate a `Bytes` value that is expected to represent printable ASCII text.
///
/// Callers that store evidence hashes, metadata URIs, or any other externally-
/// supplied byte sequence as a string must pass the value through this function
/// before acting on it.  Three classes of attack / misconfiguration are blocked:
///
/// 1. **Injected nulls** — embedded `\x00` bytes that would cause C-style string
///    truncation if the value is ever forwarded to a host SDK function or an
///    off-chain indexer expecting a NUL-terminated string.
/// 2. **Malformed / non-printable bytes** — any octet outside the printable ASCII
///    range `0x20..=0x7E` (space through `~`).  This rejects high-byte sequences
///    that look like raw binary data rather than a text hash, and it ensures the
///    value can be round-tripped through JSON without escaping surprises.
/// 3. **Oversized payload** — a length that exceeds `MAX_STRINGIFIED_BYTES_LEN`,
///    preventing unbounded ledger writes and instruction-budget exhaustion.
///
/// # Arguments
/// * `e` — Soroban environment, used to abort with a typed `ContractError`.
/// * `data` — The `Bytes` value to validate.
///
/// # Panics
/// | Condition | Error |
/// |-----------|-------|
/// | `data.len() > MAX_STRINGIFIED_BYTES_LEN` | `ContractError::BytesTooLarge` |
/// | Any byte is `\x00` | `ContractError::InvalidStringifiedBytes` |
/// | Any byte is outside `0x20..=0x7E` | `ContractError::InvalidStringifiedBytes` |
///
/// # Example
/// ```ignore
/// verify_stringified_bytes_bytes(&e, &Bytes::from_slice(&e, b"QmXoypiz..."));
/// ```
pub fn verify_stringified_bytes_bytes(e: &Env, data: &Bytes) {
    if data.len() > MAX_STRINGIFIED_BYTES_LEN {
        panic_with_error!(e, ContractError::BytesTooLarge);
    }
    for byte in data.iter() {
        if byte == 0x00 {
            panic_with_error!(e, ContractError::InvalidStringifiedBytes);
        }
        if !(0x20..=0x7e).contains(&byte) {
            panic_with_error!(e, ContractError::InvalidStringifiedBytes);
        }
    }
}

/// Default minimum bond amount (1 token in normalized 18-decimal format).
/// Kept as a re-export for callers that need the default without an Env.
pub const MIN_BOND_AMOUNT: i128 = 1_000_000_000_000_000_000;

/// Default maximum bond amount (100M tokens in 18-decimal format).
/// Kept as a re-export for callers that need the default without an Env.
pub const MAX_BOND_AMOUNT: i128 = 100_000_000_000_000_000_000_000_000;

/// Validates that a bond amount is within the governed bounds.
///
/// Reads the current minimum and maximum from the governance-controlled
/// parameters (see [`crate::parameters`]) rather than compile-time constants,
/// so tokens with different decimals can be tuned without redeploying.
///
/// # Arguments
/// * `e` - Soroban environment, used to abort with a typed `ContractError`
/// * `amount` - The bond amount to validate
///
/// # Panics
/// * `ContractError::InvalidBondAmount` if amount is negative
/// * `ContractError::BondAmountBelowMinimum` if amount is less than MIN_BOND_AMOUNT
/// * `ContractError::BondAmountExceedsMaximum` if amount is greater than MAX_BOND_AMOUNT
pub fn validate_bond_amount(e: &Env, amount: i128) {
/// * `e` - Soroban environment (used to read governed parameters)
/// * `amount` - The bond amount to validate
///
/// # Panics
/// * If amount is less than the governed minimum
/// * If amount is greater than the governed maximum
/// * If amount is negative
pub fn validate_bond_amount(e: &Env, amount: i128) {
    let min = crate::parameters::get_min_bond_amount(e);
    let max = crate::parameters::get_max_bond_amount(e);

    if amount < 0 {
        panic_with_error!(e, ContractError::InvalidBondAmount);
    }

    if amount < MIN_BOND_AMOUNT {
        panic_with_error!(e, ContractError::BondAmountBelowMinimum);
    }

    if amount > MAX_BOND_AMOUNT {
        panic_with_error!(e, ContractError::BondAmountExceedsMaximum);
    if amount < min {
        panic!(
            "bond amount below minimum required: {} (minimum: {})",
            amount, min
        );
    }

    if amount > max {
        panic!(
            "bond amount exceeds maximum allowed: {} (maximum: {})",
            amount, max
        );
    }
}

/// Validates a bond amount after normalizing it to 18 decimals.
///
/// When a bond token is configured, the raw token amount is scaled to the
/// normalized 18-decimal format (see [`normalization::normalize`]) before the
/// bounds check, so `MIN_BOND_AMOUNT` / `MAX_BOND_AMOUNT` mean the same
/// economic value regardless of the token's decimals (e.g. 7-decimal USDC).
/// In phantom-balance mode (no token configured) the raw amount is validated
/// unchanged.
pub fn validate_bond_amount_for_token(e: &Env, amount: i128) {
    if token_integration::has_token(e) {
        let token = token_integration::get_token(e);
        validate_bond_amount(e, normalization::normalize(e, &token, amount));
    } else {
        validate_bond_amount(e, amount);
    }
}

// Duration Validation Module
//
// Provides validation logic for bond durations including minimum and maximum limit
// enforcement. All bond creations must pass duration validation before proceeding.
//
// Constraints:
// - Minimum Duration: Bonds must have a duration of at least 1 day (86_400 seconds)
//   to prevent trivially short bonds that offer no meaningful commitment.
// - Maximum Duration: Bonds are capped at 365 days (31_536_000 seconds) to limit
//   excessive lock-up risk and contract state lifetime.

/// Minimum bond duration in seconds (1 day = 86_400 seconds).
pub const MIN_BOND_DURATION: u64 = 86_400;

/// Maximum bond duration in seconds (365 days = 31_536_000 seconds).
pub const MAX_BOND_DURATION: u64 = 31_536_000;

/// Validate that a bond duration falls within the allowed range.
///
/// # Arguments
/// * `e` - Soroban environment, used to abort with a typed `ContractError`.
/// * `duration` - The bond duration in seconds to validate.
///
/// # Panics
/// * `ContractError::BondDurationTooShort` if `duration` < `MIN_BOND_DURATION` (1 day)
/// * `ContractError::BondDurationTooLong` if `duration` > `MAX_BOND_DURATION` (365 days)
pub fn validate_bond_duration(e: &Env, duration: u64) {
    if duration < MIN_BOND_DURATION {
        panic_with_error!(e, ContractError::BondDurationTooShort);
    }
    if duration > MAX_BOND_DURATION {
        panic_with_error!(e, ContractError::BondDurationTooLong);
    }
}

/// Require a vector to be non-empty, rejecting empty vectors with a typed error
/// rather than downstream panics.
pub fn require_non_empty_vec<T>(e: &Env, v: &Vec<T>) {
    if v.is_empty() {
        panic_with_error!(e, ContractError::EmptyBatch);
    }
}

/// Verifies that a batch size is non-zero and does not exceed the maximum allowed size.
///
/// # Arguments
/// * `e` - Soroban environment
/// * `len` - The actual size of the batch
/// * `max_size` - The maximum allowed size for this batch operation
///
/// # Panics
/// * `ContractError::EmptyBatch` if `len == 0`
/// * `ContractError::BatchTooLarge` if `len > max_size`
pub fn verify_batch_size(e: &Env, len: u32, max_size: u32) {
    if len == 0 {
        panic_with_error!(e, ContractError::EmptyBatch);
    }
    if len > max_size {
        panic_with_error!(e, ContractError::BatchTooLarge);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;
    use soroban_sdk::{Address, Bytes, Env, String};

    #[test]
    fn test_require_finite_bytes_accepts_within_bound() {
        let env = Env::default();
        let value = Bytes::from_slice(&env, &[1_u8; 10]);
        // Should not panic.
        require_finite_bytes(&env, &value, MAX_FINITE_BYTES_LENGTH);
    }

    #[test]
    fn test_require_finite_bytes_accepts_exactly_at_bound() {
        let env = Env::default();
        let value = Bytes::from_slice(&env, &[0_u8; MAX_FINITE_BYTES_LENGTH as usize]);
        // Should not panic: len == max is allowed.
        require_finite_bytes(&env, &value, MAX_FINITE_BYTES_LENGTH);
    }

    #[test]
    #[should_panic]
    fn test_require_finite_bytes_rejects_oversized_input() {
        let env = Env::default();
        let value = Bytes::from_slice(&env, &[0_u8; (MAX_FINITE_BYTES_LENGTH + 1) as usize]);
        require_finite_bytes(&env, &value, MAX_FINITE_BYTES_LENGTH);
    }

    #[test]
    fn test_verify_stringified_bytes_accepts_hex_and_base64() {
        let env = Env::default();

        assert_eq!(
            verify_stringified_bytes(&String::from_str(&env, "deadbeef")),
            Ok(())
        );
        assert_eq!(
            verify_stringified_bytes(&String::from_str(&env, "SGVsbG8=")),
            Ok(())
        );
        assert_eq!(
            verify_stringified_bytes(&String::from_str(&env, "SGVsbG8")),
            Ok(())
        );
    }

    #[test]
    fn test_verify_stringified_bytes_rejects_malformed_input() {
        let env = Env::default();

        for input in ["not-valid@", "A", "AB==", "SGV=sbG8"] {
            assert_eq!(
                verify_stringified_bytes(&String::from_str(&env, input)),
                Err(ContractError::InvalidStringifiedBytes),
                "input should be rejected: {input}"
            );
        }
    }

    #[test]
    fn test_verify_stringified_bytes_rejects_oversized_input() {
        let env = Env::default();
        let oversized = "A".repeat(MAX_STRINGIFIED_BYTES_LENGTH as usize + 1);

        assert_eq!(
            verify_stringified_bytes(&String::from_str(&env, &oversized)),
            Err(ContractError::InvalidStringifiedBytes)
        );
    }

    #[test]
    fn test_validate_bond_amount_valid() {
        let env = Env::default();
        // Test valid amounts within range
        validate_bond_amount(&env, MIN_BOND_AMOUNT);
        validate_bond_amount(&env, MAX_BOND_AMOUNT);
        validate_bond_amount(&env, (MIN_BOND_AMOUNT + MAX_BOND_AMOUNT) / 2);
        let e = Env::default();
        // Production defaults: MIN = 1e18, MAX = 1e26
        validate_bond_amount(&e, MIN_BOND_AMOUNT);
        validate_bond_amount(&e, MAX_BOND_AMOUNT);
        validate_bond_amount(&e, (MIN_BOND_AMOUNT + MAX_BOND_AMOUNT) / 2);
    }

    #[test]
    #[should_panic(expected = "#240")]
    fn test_validate_bond_amount_below_minimum() {
        let env = Env::default();
        validate_bond_amount(&env, MIN_BOND_AMOUNT - 1);
        let e = Env::default();
        validate_bond_amount(&e, MIN_BOND_AMOUNT - 1);
    }

    #[test]
    #[should_panic(expected = "#240")]
    fn test_validate_bond_amount_zero() {
        let env = Env::default();
        validate_bond_amount(&env, 0);
        let e = Env::default();
        validate_bond_amount(&e, 0);
    }

    #[test]
    #[should_panic(expected = "#214")]
    fn test_validate_bond_amount_negative() {
        let env = Env::default();
        validate_bond_amount(&env, -1);
        let e = Env::default();
        validate_bond_amount(&e, -1);
    }

    #[test]
    #[should_panic(expected = "#241")]
    fn test_validate_bond_amount_above_maximum() {
        let env = Env::default();
        validate_bond_amount(&env, MAX_BOND_AMOUNT + 1);
        let e = Env::default();
        validate_bond_amount(&e, MAX_BOND_AMOUNT + 1);
    }

    #[test]
    fn test_validate_bond_amount_min_boundary_accepts() {
        let env = Env::default();
        // Exact minimum boundary must be accepted.
        validate_bond_amount(&env, MIN_BOND_AMOUNT);
        let e = Env::default();
        validate_bond_amount(&e, MIN_BOND_AMOUNT);
    }

    #[test]
    fn test_validate_bond_amount_max_boundary_accepts() {
        let env = Env::default();
        // Exact maximum boundary must be accepted.
        validate_bond_amount(&env, MAX_BOND_AMOUNT);
        let e = Env::default();
        validate_bond_amount(&e, MAX_BOND_AMOUNT);
    }

    #[test]
    fn test_min_bond_amount_settable_via_governance() {
        let e = Env::default();
        let admin = Address::generate(&e);
        e.mock_all_auths();
        e.storage().instance().set(&crate::DataKey::Admin, &admin);

        // Set a custom minimum for a 7-decimal token (0.1 tokens = 1_000_000 raw)
        crate::parameters::set_min_bond_amount(&e, &admin, 100_000_000_000_000_000);
        assert_eq!(
            crate::parameters::get_min_bond_amount(&e),
            100_000_000_000_000_000
        );

        // Amount below the new minimum must now fail.
        let result = std::panic::catch_unwind(|| {
            validate_bond_amount(&e, 50_000_000_000_000_000);
        });
        assert!(result.is_err());
    }

    #[test]
    fn test_max_bond_amount_settable_via_governance() {
        let e = Env::default();
        let admin = Address::generate(&e);
        e.mock_all_auths();
        e.storage().instance().set(&crate::DataKey::Admin, &admin);

        // Set a custom maximum (1M tokens)
        crate::parameters::set_max_bond_amount(&e, &admin, 1_000_000_000_000_000_000_000_000);
        assert_eq!(
            crate::parameters::get_max_bond_amount(&e),
            1_000_000_000_000_000_000_000_000
        );
    }

    #[test]
    fn test_seven_decimal_amounts_validate() {
        let e = Env::default();
        // 0.1 tokens at 7 decimals = 1_000_000 raw. Normalized to 18 decimals
        // this is 100_000_000_000_000_000 (1e17). With default MIN of 1e18,
        // a 0.1-token bond is below the minimum — governed value can lower it.
        let admin = Address::generate(&e);
        e.mock_all_auths();
        e.storage().instance().set(&crate::DataKey::Admin, &admin);
        crate::parameters::set_min_bond_amount(&e, &admin, 10_000_000_000_000_000);

        // 0.1 tokens normalized (1e17) must pass the lowered minimum.
        validate_bond_amount(&e, 100_000_000_000_000_000);
    }

    // ─── Address Validation Tests ─────────────────────────────────────────

    #[test]
    fn test_validate_recipient_valid() {
        let env = Env::default();
        let recipient = Address::generate(&env);
        let contract = Address::generate(&env);
        // Should not panic for valid, different addresses
        validate_recipient(&env, &recipient, &contract);
    }

    #[test]
    #[should_panic(expected = "#244")]
    fn test_validate_recipient_self_transfer() {
        let env = Env::default();
        let address = Address::generate(&env);
        // Should panic when recipient equals contract
        validate_recipient(&env, &address, &address);
    }

    // ─── Duration Boundary Tests ──────────────────────────────────────────

    #[test]
    fn test_validate_bond_duration_min_boundary_accepts() {
        let env = Env::default();
        // Exact minimum duration must be accepted.
        validate_bond_duration(&env, MIN_BOND_DURATION);
    }

    #[test]
    fn test_validate_bond_duration_max_boundary_accepts() {
        let env = Env::default();
        // Exact maximum duration must be accepted.
        validate_bond_duration(&env, MAX_BOND_DURATION);
    }

    #[test]
    #[should_panic(expected = "#242")]
    fn test_validate_bond_duration_below_minimum() {
        let env = Env::default();
        validate_bond_duration(&env, MIN_BOND_DURATION - 1);
    }

    #[test]
    #[should_panic(expected = "#243")]
    fn test_validate_bond_duration_above_maximum() {
        let env = Env::default();
        validate_bond_duration(&env, MAX_BOND_DURATION + 1);
    }

    // ─── Batch Size Boundary Tests ────────────────────────────────────────

    #[test]
    fn test_verify_batch_size_accepts_at_minimum() {
        let env = Env::default();
        // len == 1 is the smallest valid batch.
        verify_batch_size(&env, 1, 10);
    }

    #[test]
    fn test_verify_batch_size_accepts_at_maximum() {
        let env = Env::default();
        // len == max_size is allowed (inclusive upper bound).
        verify_batch_size(&env, 10, 10);
    }

    #[test]
    #[should_panic]
    fn test_verify_batch_size_rejects_empty() {
        let env = Env::default();
        verify_batch_size(&env, 0, 10);
    }

    #[test]
    #[should_panic]
    fn test_verify_batch_size_rejects_above_maximum() {
        let env = Env::default();
        verify_batch_size(&env, 11, 10);
    }

    // ─── Stringified Bytes (Bytes) Boundary Tests ─────────────────────────

    #[test]
    fn test_verify_stringified_bytes_bytes_accepts_at_bound() {
        let env = Env::default();
        let data = Bytes::from_slice(&env, &[b'a'; MAX_STRINGIFIED_BYTES_LEN as usize]);
        // len == max is allowed.
        verify_stringified_bytes_bytes(&env, &data);
    }

    #[test]
    #[should_panic(expected = "#239")]
    fn test_verify_stringified_bytes_bytes_rejects_oversized() {
        let env = Env::default();
        let data = Bytes::from_slice(&env, &[b'a'; MAX_STRINGIFIED_BYTES_LEN as usize + 1]);
        verify_stringified_bytes_bytes(&env, &data);
    }

    #[test]
    #[should_panic(expected = "#230")]
    fn test_verify_stringified_bytes_bytes_rejects_null() {
        let env = Env::default();
        let data = Bytes::from_slice(&env, &[0x00_u8]);
        verify_stringified_bytes_bytes(&env, &data);
    }

    #[test]
    #[should_panic(expected = "#230")]
    fn test_verify_stringified_bytes_bytes_rejects_non_printable() {
        let env = Env::default();
        let data = Bytes::from_slice(&env, &[0x1f_u8]);
        verify_stringified_bytes_bytes(&env, &data);
    }
}
