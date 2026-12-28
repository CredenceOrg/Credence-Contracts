#![no_std]
#![deny(clippy::float_arithmetic)]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]
use credence_errors::ContractError;
use ethnum::U256;
use soroban_sdk::{panic_with_error, Env};

pub mod fixed_point;
pub mod rate;
pub mod time;
pub mod timestamp;

#[allow(deprecated)]
pub use fixed_point::{
    checked_div_wad, checked_div_wad_up, checked_mul_wad, checked_mul_wad_up, div_wad, div_wad_up,
    mul_wad, mul_wad_up, sat_div_wad, sat_mul_wad, WAD,
};
pub use rate::{Rate, MAX_COMPOUND_PERIODS};
pub use time::{
    SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, SECONDS_PER_WEEK, SECONDS_PER_YEAR,
};
pub use timestamp::Timestamp;

/// Fixed-point denominator for basis-point calculations.
pub const BPS_DENOMINATOR: i128 = 10_000;

/// Fixed-point denominator for percentage calculations.
pub const PERCENT_DENOMINATOR: i128 = 100;

/// Multiply a value by basis points and divide by [`BPS_DENOMINATOR`].
/// Returns `(value.saturating_mul(bps as i128)) / BPS_DENOMINATOR`.
///
/// **Note:** This saturating helper is lossy — if `value * bps` overflows `i128`,
/// the product saturates before division (yielding `i128::MAX / 10_000` or
/// `i128::MIN / 10_000`) and callers cannot detect the overflow. For accounting
/// paths that require exactness and error reporting, use [`checked_bps`].
#[inline]
pub fn bps(value: i128, bps: u32) -> i128 {
    value.saturating_mul(bps as i128) / BPS_DENOMINATOR
}

/// Checked basis-point calculation: `(value * bps) / BPS_DENOMINATOR`,
/// truncated toward zero.
///
/// Uses [`checked_mul_div_i128`] with a 256-bit intermediate so values near
/// `i128::MAX` / `i128::MIN` succeed without intermediate overflow.
///
/// # Errors
///
/// * [`ContractError::InvalidFeeBps`] when `bps > 10_000` (`BPS_DENOMINATOR`).
/// * [`ContractError::Overflow`] if the final quotient does not fit in `i128`.
///
/// # Examples
///
/// ```
/// use credence_errors::ContractError;
/// use credence_math::checked_bps;
///
/// assert_eq!(checked_bps(10_000, 250), Ok(250));
/// assert_eq!(checked_bps(i128::MAX, 10_000), Ok(i128::MAX));
/// assert_eq!(checked_bps(10_000, 10_001), Err(ContractError::InvalidFeeBps));
/// ```
#[inline]
#[must_use = "handle the basis-point result or error"]
pub fn checked_bps(value: i128, bps: u32) -> Result<i128, ContractError> {
    if bps > BPS_DENOMINATOR as u32 {
        return Err(ContractError::InvalidFeeBps);
    }
    checked_mul_div_i128(value, bps as i128, BPS_DENOMINATOR, Rounding::Down)
}

/// Convert basis points to a u64 numerator.
#[inline]
pub fn bps_u64(bps: u32) -> u64 {
    bps as u64
}

/// Saturating multiply by basis points: `(value * bps) / BPS_DENOMINATOR`.
/// Saturates on overflow instead of panicking.
#[inline]
pub fn sat_mul_bps(value: i128, bps: u32) -> i128 {
    let num = value.saturating_mul(bps as i128);
    num.saturating_div(BPS_DENOMINATOR)
}

/// Split a value into fee and net portions based on basis points.
/// Returns `(fee, net)` where `fee = (value.saturating_mul(bps as i128)) / BPS_DENOMINATOR`
/// and `net = value.saturating_sub(fee)`.
///
/// **Note:** This saturating helper is lossy — if `value * bps` overflows `i128`,
/// `fee` saturates to `i128::MAX / 10_000` (or `i128::MIN / 10_000`), and the
/// returned `(fee, net)` may not represent the true fee split. For accounting
/// paths that require `fee + net == value` and overflow detection, use
/// [`checked_split_bps`].
#[inline]
pub fn split_bps(value: i128, bps: u32) -> (i128, i128) {
    let fee = value.saturating_mul(bps as i128) / BPS_DENOMINATOR;
    let net = value.saturating_sub(fee);
    (fee, net)
}

/// Checked split of a value into `(fee, net)` portions based on basis points.
///
/// Computes `fee = checked_bps(value, bps)?` and `net = checked_sub_i128(value, fee)?`,
/// guaranteeing `fee + net == value` on every `Ok((fee, net))` result.
///
/// # Errors
///
/// * [`ContractError::InvalidFeeBps`] when `bps > 10_000` (`BPS_DENOMINATOR`).
/// * [`ContractError::Overflow`] if the fee calculation or subtraction overflows `i128`.
///
/// # Examples
///
/// ```
/// use credence_errors::ContractError;
/// use credence_math::checked_split_bps;
///
/// assert_eq!(checked_split_bps(10_000, 250), Ok((250, 9_750)));
/// assert_eq!(checked_split_bps(i128::MAX, 10_000), Ok((i128::MAX, 0)));
/// assert_eq!(checked_split_bps(10_000, 10_001), Err(ContractError::InvalidFeeBps));
/// ```
#[inline]
#[must_use = "handle the (fee, net) split result or error"]
pub fn checked_split_bps(value: i128, bps: u32) -> Result<(i128, i128), ContractError> {
    let fee = checked_bps(value, bps)?;
    let net = checked_sub_i128(value, fee)?;
    Ok((fee, net))
}

/// Rounding behavior for [`mul_div_i128`] and [`sat_mul_div_i128`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rounding {
    /// Truncate the fractional remainder toward zero.
    Down,
    /// Round away from zero when the division leaves a remainder.
    Up,
    /// Round to the nearest integer, with exact half-way cases rounded away from zero.
    Nearest,
}

/// Unwrap a `Result<T, ContractError>` by aborting with a typed Soroban
/// `ContractError` via `panic_with_error!`.
///
/// Preferred over legacy message-taking wrappers whenever an `&Env` is in scope.
#[inline]
pub fn unwrap_or_panic_error<T>(env: &Env, result: Result<T, ContractError>) -> T {
    match result {
        Ok(value) => value,
        Err(err) => panic_with_error!(env, err),
    }
}

/// Returns `None` for every `T`. [`abort_with_message`] goes through this call
/// so its `expect` is never applied to a literal `None`, which the
/// `unnecessary_literal_unwrap` clippy lint rejects under `-D warnings`.
#[inline]
fn no_value<T>() -> Option<T> {
    None
}

/// Abort with a fixed message. Used only by the legacy wrappers and
/// `Rate::compound`, which keep their historical panic text. Bare `panic!` is
/// not used here.
#[cold]
#[inline]
fn abort_with_message<T>(message: &str) -> T {
    no_value::<T>().expect(message)
}

/// Internal compatibility unwrapper for legacy helpers that do not accept an
/// `&Env`. Uses fixed static messages and never formats a runtime string.
#[inline]
fn unwrap_legacy<T>(result: Result<T, ContractError>) -> T {
    match result {
        Ok(value) => value,
        Err(ContractError::DivisionByZero) => abort_with_message("credence_math: division by zero"),
        Err(ContractError::Underflow) => abort_with_message("credence_math: arithmetic underflow"),
        Err(_) => abort_with_message("credence_math: arithmetic overflow"),
    }
}

/// Checked `u64` multiplication returning [`ContractError::Overflow`] on overflow.
#[inline]
pub fn checked_mul_u64(a: u64, b: u64) -> Result<u64, ContractError> {
    a.checked_mul(b).ok_or(ContractError::Overflow)
}

/// Checked `u64` multiplication (legacy compatibility wrapper).
///
/// Prefer [`checked_mul_u64`] or [`unwrap_or_panic_error`]. The `_message`
/// parameter is ignored; overflow aborts with a fixed static message.
#[inline]
#[must_use]
#[deprecated(note = "use checked_mul_u64 instead")]
pub fn mul_u64(a: u64, b: u64, _message: &str) -> u64 {
    unwrap_legacy(checked_mul_u64(a, b))
}

/// Floor a Unix timestamp (seconds since epoch) to the start of its UTC day.
///
/// Equivalent to `ts / SECS_PER_DAY * SECS_PER_DAY`, where
/// `SECS_PER_DAY = 86_400`. The result is the Unix timestamp of the most
/// recent midnight (00:00:00 UTC) that is `<= ts`.
///
/// # Properties
///
/// * **Idempotent**: `floor_to_day(floor_to_day(ts)) == floor_to_day(ts)`.
/// * **Monotone**: `a <= b` implies `floor_to_day(a) <= floor_to_day(b)`.
/// * **Epoch zero**: `floor_to_day(0) == 0` (epoch is already a midnight).
/// * **Range**: the result is always a multiple of `86_400`.
///
/// # Examples
///
/// ```
/// use credence_math::floor_to_day;
///
/// assert_eq!(floor_to_day(0), 0);
/// assert_eq!(floor_to_day(1_704_067_200 + 43_200), 1_704_067_200);
/// assert_eq!(floor_to_day(86_399), 0);
/// assert_eq!(floor_to_day(86_400), 86_400);
/// ```
#[inline]
#[must_use]
pub fn floor_to_day(ts: u64) -> u64 {
    (ts / SECONDS_PER_DAY) * SECONDS_PER_DAY
}

/// Checked `i128` addition returning [`ContractError::Overflow`] on overflow.
#[inline]
pub fn checked_add_i128(a: i128, b: i128) -> Result<i128, ContractError> {
    a.checked_add(b).ok_or(ContractError::Overflow)
}

/// Checked `i128` addition (legacy compatibility wrapper).
///
/// Prefer [`checked_add_i128`]. The `_message` parameter is ignored.
#[inline]
#[must_use]
#[deprecated(note = "use checked_add_i128 instead")]
pub fn add_i128(a: i128, b: i128, _message: &str) -> i128 {
    unwrap_legacy(checked_add_i128(a, b))
}

/// Checked `i128` subtraction returning [`ContractError::Underflow`] or
/// [`ContractError::Overflow`] when the result does not fit in `i128`.
#[inline]
pub fn checked_sub_i128(a: i128, b: i128) -> Result<i128, ContractError> {
    a.checked_sub(b).ok_or(if b < 0 {
        ContractError::Overflow
    } else {
        ContractError::Underflow
    })
}

/// Checked `i128` subtraction (legacy compatibility wrapper).
///
/// Prefer [`checked_sub_i128`]. The `_message` parameter is ignored.
#[inline]
#[must_use]
#[deprecated(note = "use checked_sub_i128 instead")]
pub fn sub_i128(a: i128, b: i128, _message: &str) -> i128 {
    unwrap_legacy(checked_sub_i128(a, b))
}

/// Checked `i128` multiplication returning [`ContractError::Overflow`] on overflow.
#[inline]
pub fn checked_mul_i128(a: i128, b: i128) -> Result<i128, ContractError> {
    a.checked_mul(b).ok_or(ContractError::Overflow)
}

/// Checked `i128` multiplication (legacy compatibility wrapper).
///
/// Prefer [`checked_mul_i128`]. The `_message` parameter is ignored.
#[inline]
#[must_use]
#[deprecated(note = "use checked_mul_i128 instead")]
pub fn mul_i128(a: i128, b: i128, _message: &str) -> i128 {
    unwrap_legacy(checked_mul_i128(a, b))
}

/// Checked `i128` division returning [`ContractError::DivisionByZero`] when
/// `b == 0` and [`ContractError::Overflow`] on `i128::MIN / -1`.
#[inline]
pub fn checked_div_i128(a: i128, b: i128) -> Result<i128, ContractError> {
    if b == 0 {
        return Err(ContractError::DivisionByZero);
    }
    a.checked_div(b).ok_or(ContractError::Overflow)
}

/// Checked `i128` division (legacy compatibility wrapper).
///
/// Prefer [`checked_div_i128`]. The `_message` parameter is ignored.
#[inline]
#[must_use]
#[deprecated(note = "use checked_div_i128 instead")]
pub fn div_i128(a: i128, b: i128, _message: &str) -> i128 {
    unwrap_legacy(checked_div_i128(a, b))
}

/// Checked `i128` ceiling division for positive denominator `b`.
///
/// Returns [`ContractError::DivisionByZero`] when `b == 0` and
/// [`ContractError::Overflow`] when `b < 0` or `a + (b - 1)` overflows `i128`.
#[inline]
pub fn checked_ceil_div_i128(a: i128, b: i128) -> Result<i128, ContractError> {
    if b == 0 {
        return Err(ContractError::DivisionByZero);
    }
    if b < 0 {
        return Err(ContractError::Overflow);
    }
    let adjusted = a.checked_add(b - 1).ok_or(ContractError::Overflow)?;
    adjusted.checked_div(b).ok_or(ContractError::Overflow)
}

/// Checked `i128` ceiling division (legacy compatibility wrapper).
///
/// Prefer [`checked_ceil_div_i128`]. The `_message` parameter is ignored.
#[inline]
#[must_use]
#[deprecated(note = "use checked_ceil_div_i128 instead")]
pub fn ceil_div_i128(a: i128, b: i128, _message: &str) -> i128 {
    unwrap_legacy(checked_ceil_div_i128(a, b))
}

/// Checked wide-intermediate multiply-divide: `(a * b) / denom` using a 256-bit
/// intermediate so `a * b` can exceed `i128::MAX` as long as the final rounded
/// quotient fits in `i128`.
///
/// Returns [`ContractError::DivisionByZero`] when `denom == 0`, and
/// [`ContractError::Overflow`] when the final rounded result does not fit in `i128`.
#[inline]
pub fn checked_mul_div_i128(
    a: i128,
    b: i128,
    denom: i128,
    rounding: Rounding,
) -> Result<i128, ContractError> {
    if denom == 0 {
        return Err(ContractError::DivisionByZero);
    }

    let a_abs = U256::new(a.unsigned_abs());
    let b_abs = U256::new(b.unsigned_abs());
    let denom_abs = U256::new(denom.unsigned_abs());

    let product = a_abs * b_abs;
    let mut quotient = product / denom_abs;
    let rem = product % denom_abs;

    let round_up = match rounding {
        Rounding::Down => false,
        Rounding::Up => rem != U256::ZERO,
        Rounding::Nearest => {
            // Round half away from zero: 2 * rem >= denom_abs
            rem * U256::new(2) >= denom_abs
        }
    };

    if round_up {
        quotient = quotient
            .checked_add(U256::ONE)
            .ok_or(ContractError::Overflow)?;
    }
    let negative = (a < 0) ^ (b < 0) ^ (denom < 0);
    let limit = if negative {
        1u128 << 127
    } else {
        i128::MAX as u128
    };
    if quotient > U256::new(limit) {
        return Err(ContractError::Overflow);
    }
    let magnitude = quotient.as_u128() as i128;
    Ok(if negative {
        magnitude.wrapping_neg()
    } else {
        magnitude
    })
}

/// Exact multiply-divide: `(a * b) / denom` with a 256-bit intermediate, rounded
/// according to `rounding`. The `msg` parameter is ignored; failures abort with
/// a fixed static message.
#[inline]
#[must_use]
#[deprecated(note = "use checked_mul_div_i128 instead")]
pub fn mul_div_i128(a: i128, b: i128, denom: i128, rounding: Rounding, _msg: &str) -> i128 {
    unwrap_legacy(checked_mul_div_i128(a, b, denom, rounding))
}

/// Saturating multiply-divide: `(a * b) / denom` over a 256-bit intermediate.
/// Rounds according to `rounding`. Clamps on overflow and returns `0` when
/// `denom == 0`.
#[inline]
#[must_use]
pub fn sat_mul_div_i128(a: i128, b: i128, denom: i128, rounding: Rounding) -> i128 {
    match checked_mul_div_i128(a, b, denom, rounding) {
        Ok(value) => value,
        Err(ContractError::DivisionByZero) => 0,
        Err(_) if (a < 0) ^ (b < 0) ^ (denom < 0) => i128::MIN,
        Err(_) => i128::MAX,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_mul_u64_works_and_reports_overflow() {
        assert_eq!(checked_mul_u64(6, 7), Ok(42));
        assert_eq!(checked_mul_u64(u64::MAX, 2), Err(ContractError::Overflow));
    }

    #[test]
    fn checked_add_sub_mul_div_i128_report_typed_errors() {
        assert_eq!(checked_add_i128(10, 20), Ok(30));
        assert_eq!(checked_add_i128(i128::MAX, 1), Err(ContractError::Overflow));

        assert_eq!(checked_sub_i128(20, 10), Ok(10));
        assert_eq!(
            checked_sub_i128(i128::MIN, 1),
            Err(ContractError::Underflow)
        );
        assert_eq!(
            checked_sub_i128(i128::MAX, -1),
            Err(ContractError::Overflow)
        );

        assert_eq!(checked_mul_i128(6, -7), Ok(-42));
        assert_eq!(checked_mul_i128(i128::MAX, 2), Err(ContractError::Overflow));

        assert_eq!(checked_div_i128(42, 6), Ok(7));
        assert_eq!(checked_div_i128(42, 0), Err(ContractError::DivisionByZero));
        assert_eq!(
            checked_div_i128(i128::MIN, -1),
            Err(ContractError::Overflow)
        );
    }

    #[test]
    fn checked_ceil_div_i128_works_and_reports_typed_errors() {
        assert_eq!(checked_ceil_div_i128(10, 3), Ok(4));
        assert_eq!(checked_ceil_div_i128(9, 3), Ok(3));
        assert_eq!(
            checked_ceil_div_i128(10, 0),
            Err(ContractError::DivisionByZero)
        );
        assert_eq!(checked_ceil_div_i128(10, -1), Err(ContractError::Overflow));
        assert_eq!(
            checked_ceil_div_i128(i128::MAX, 2),
            Err(ContractError::Overflow)
        );
    }

    #[test]
    fn checked_mul_div_i128_wide_intermediate_and_typed_errors() {
        assert_eq!(
            checked_mul_div_i128(i128::MAX, WAD, WAD, Rounding::Down),
            Ok(i128::MAX)
        );
        assert_eq!(
            checked_mul_div_i128(i128::MIN, WAD, WAD, Rounding::Down),
            Ok(i128::MIN)
        );
        assert_eq!(
            checked_mul_div_i128(10, 1, 0, Rounding::Down),
            Err(ContractError::DivisionByZero)
        );
        assert_eq!(
            checked_mul_div_i128(i128::MAX, 2, 1, Rounding::Down),
            Err(ContractError::Overflow)
        );
        assert_eq!(checked_mul_div_i128(3, 1, 2, Rounding::Nearest), Ok(2));
        assert_eq!(checked_mul_div_i128(1, 1, 3, Rounding::Nearest), Ok(0));
    }

    #[test]
    fn sat_mul_div_i128_clamps_and_rounds_like_checked() {
        // 1/3 is below one half, so Nearest must not round up.
        assert_eq!(sat_mul_div_i128(1, 1, 3, Rounding::Nearest), 0);
        assert_eq!(sat_mul_div_i128(3, 1, 2, Rounding::Nearest), 2);
        // Zero denominator returns 0 for the saturating form.
        assert_eq!(sat_mul_div_i128(1, 1, 0, Rounding::Down), 0);
        // Overflow clamps to the sign-appropriate bound.
        assert_eq!(sat_mul_div_i128(i128::MAX, 2, 1, Rounding::Down), i128::MAX);
        assert_eq!(sat_mul_div_i128(i128::MIN, 2, 1, Rounding::Down), i128::MIN);
        assert_eq!(
            sat_mul_div_i128(i128::MAX, -2, 1, Rounding::Down),
            i128::MIN
        );
    }

    #[test]
    fn bps_and_split_bps_compute_and_saturate() {
        assert_eq!(bps(10_000, 100), 100);
        assert_eq!(bps(1_000_000, 0), 0);
        assert_eq!(bps(500, BPS_DENOMINATOR as u32), 500);
        assert_eq!(bps(i128::MAX, 10_000), i128::MAX / BPS_DENOMINATOR);
        assert_eq!(bps(i128::MIN, 10_000), i128::MIN / BPS_DENOMINATOR);

        assert_eq!(split_bps(10_000, 250), (250, 9_750));
        assert_eq!(split_bps(0, 500), (0, 0));
        assert_eq!(split_bps(1_000, BPS_DENOMINATOR as u32), (1_000, 0));
        let (sat_fee, sat_net) = split_bps(i128::MAX, 10_000);
        assert_eq!(sat_fee, i128::MAX / BPS_DENOMINATOR);
        assert_eq!(sat_net, i128::MAX - sat_fee);
    }

    #[test]
    fn checked_bps_and_checked_split_bps_cases() {
        // Zero value
        assert_eq!(checked_bps(0, 0), Ok(0));
        assert_eq!(checked_bps(0, 500), Ok(0));
        assert_eq!(checked_bps(0, 10_000), Ok(0));
        assert_eq!(checked_split_bps(0, 500), Ok((0, 0)));

        // bps = 0
        assert_eq!(checked_bps(1_000_000, 0), Ok(0));
        assert_eq!(checked_split_bps(1_000_000, 0), Ok((0, 1_000_000)));

        // bps = 10_000 (100%)
        assert_eq!(checked_bps(500, 10_000), Ok(500));
        assert_eq!(checked_split_bps(500, 10_000), Ok((500, 0)));

        // bps = 10_001 (> 100%) -> InvalidFeeBps
        assert_eq!(checked_bps(10_000, 10_001), Err(ContractError::InvalidFeeBps));
        assert_eq!(
            checked_split_bps(10_000, 10_001),
            Err(ContractError::InvalidFeeBps)
        );
        assert_eq!(checked_bps(0, u32::MAX), Err(ContractError::InvalidFeeBps));
        assert_eq!(
            checked_split_bps(0, u32::MAX),
            Err(ContractError::InvalidFeeBps)
        );

        // i128::MAX and i128::MIN with bps = 10_000 (256-bit intermediate)
        assert_eq!(checked_bps(i128::MAX, 10_000), Ok(i128::MAX));
        assert_eq!(checked_split_bps(i128::MAX, 10_000), Ok((i128::MAX, 0)));
        assert_eq!(checked_bps(i128::MIN, 10_000), Ok(i128::MIN));
        assert_eq!(checked_split_bps(i128::MIN, 10_000), Ok((i128::MIN, 0)));

        // Negative values truncate toward zero
        assert_eq!(checked_bps(-10_000, 250), Ok(-250));
        assert_eq!(checked_split_bps(-10_000, 250), Ok((-250, -9_750)));
        assert_eq!(checked_bps(-99, 500), Ok(-4));
        assert_eq!(checked_split_bps(-99, 500), Ok((-4, -95)));
    }

    #[test]
    fn checked_split_bps_preserves_sum_invariant() {
        let values: [i128; 11] = [
            i128::MIN,
            i128::MIN + 1,
            -1_000_000_007,
            -999,
            -1,
            0,
            1,
            999,
            1_000_000_007,
            i128::MAX - 1,
            i128::MAX,
        ];
        let bps_values: [u32; 8] = [0, 1, 33, 250, 3_333, 5_000, 9_999, 10_000];

        for value in values {
            for bps_val in bps_values {
                let (fee, net) = checked_split_bps(value, bps_val)
                    .expect("valid bps must succeed for all i128 values");
                assert_eq!(
                    fee.checked_add(net),
                    Some(value),
                    "fee + net != value for value={value}, bps={bps_val}"
                );
            }
        }
    }

    #[test]
    fn unwrap_or_panic_error_returns_ok_value() {
        let env = Env::default();
        assert_eq!(unwrap_or_panic_error(&env, checked_add_i128(2, 3)), 5);
    }
}

#[cfg(test)]
mod wad_boundary_tests {
    use super::*;

    #[test]
    fn checked_mul_wad_exact_boundaries() {
        // Identity and exact products.
        assert_eq!(checked_mul_wad(WAD, WAD), Ok(WAD));
        assert_eq!(checked_mul_wad(2 * WAD, 3 * WAD), Ok(6 * WAD));
        assert_eq!(checked_mul_wad(0, i128::MAX), Ok(0));
        assert_eq!(checked_mul_wad(i128::MAX, 0), Ok(0));
        assert_eq!(checked_mul_wad(0, i128::MIN), Ok(0));
        // Largest operand whose scaled product still fits: result is
        // (MAX / WAD) * 1 / WAD.
        assert_eq!(
            checked_mul_wad(i128::MAX / WAD, 1),
            Ok(i128::MAX / WAD / WAD)
        );
        // (MIN / WAD) * 1 / WAD stays in range (truncation toward zero).
        assert_eq!(
            checked_mul_wad(i128::MIN / WAD, 1),
            Ok(i128::MIN / WAD / WAD)
        );
    }

    #[test]
    fn checked_mul_wad_wide_intermediate_fits() {
        // The raw product a * b exceeds i128::MAX in these cases, but the
        // WAD-scaled result fits, so the 256-bit intermediate returns Ok.
        assert_eq!(checked_mul_wad(i128::MAX, WAD), Ok(i128::MAX));
        assert_eq!(checked_mul_wad(i128::MIN, WAD), Ok(i128::MIN));
        assert_eq!(checked_mul_wad(WAD, i128::MAX), Ok(i128::MAX));
        assert_eq!(checked_mul_wad(WAD, i128::MIN), Ok(i128::MIN));
        assert_eq!(checked_mul_wad(i128::MAX, -WAD), Ok(-i128::MAX));
        // MIN * -1 has raw product 2^127, which is out of range before the
        // WAD division. After dividing by WAD it is 2^127 / 10^18, truncated.
        assert_eq!(checked_mul_wad(i128::MIN, -1), Ok(-(i128::MIN / WAD)));
        // One past the largest fitting value of MAX / WAD: (MAX / WAD + 1) * WAD / WAD.
        assert_eq!(
            checked_mul_wad(i128::MAX / WAD + 1, WAD),
            Ok(i128::MAX / WAD + 1)
        );
        // (MAX / 2) * 2 = MAX - 1, which fits.
        assert_eq!(checked_mul_wad(i128::MAX / 2, 2 * WAD), Ok(i128::MAX - 1));
    }

    #[test]
    fn checked_mul_wad_overflow_boundaries() {
        // True results that do not fit in i128 after the WAD division.
        assert_eq!(
            checked_mul_wad(i128::MAX, 2 * WAD),
            Err(ContractError::Overflow)
        );
        assert_eq!(
            checked_mul_wad(i128::MIN, 2 * WAD),
            Err(ContractError::Overflow)
        );
        assert_eq!(
            checked_mul_wad(i128::MAX, -2 * WAD),
            Err(ContractError::Overflow)
        );
        // One past the largest fitting value: (MAX / 2 + 1) * 2 = MAX + 1.
        assert_eq!(
            checked_mul_wad(i128::MAX / 2 + 1, 2 * WAD),
            Err(ContractError::Overflow)
        );
    }

    #[test]
    fn checked_mul_wad_sign_and_rounding() {
        // Positive product truncates toward zero: 1.5 -> 1.
        assert_eq!(checked_mul_wad(3, WAD / 2), Ok(1));
        // Negative product truncates toward zero: -1.5 -> -1 (not -2).
        assert_eq!(checked_mul_wad(-3, WAD / 2), Ok(-1));
        // Opposite signs yield a negative result.
        assert_eq!(checked_mul_wad(-WAD, WAD), Ok(-WAD));
        assert_eq!(checked_mul_wad(WAD, -WAD), Ok(-WAD));
        // Same signs yield a positive result.
        assert_eq!(checked_mul_wad(-WAD, -WAD), Ok(WAD * WAD / WAD));
        // -MAX * 1 fits and stays negative.
        assert_eq!(checked_mul_wad(i128::MIN + 1, 1), Ok((i128::MIN + 1) / WAD));
        // An exact negative result must not be rounded away from zero.
        assert_eq!(checked_mul_wad(-2 * WAD, WAD / 2), Ok(-WAD));
    }

    #[test]
    fn checked_div_wad_exact_boundaries() {
        assert_eq!(checked_div_wad(WAD, WAD), Ok(WAD));
        assert_eq!(checked_div_wad(2 * WAD, WAD), Ok(2 * WAD));
        assert_eq!(checked_div_wad(WAD, 2 * WAD), Ok(WAD / 2));
        assert_eq!(checked_div_wad(0, WAD), Ok(0));
        // Largest dividend whose scaled quotient still fits.
        let a = i128::MAX / WAD;
        assert_eq!(checked_div_wad(a, 1), Ok(a * WAD));
        // Smallest (most negative) dividend that still fits.
        let b = i128::MIN / WAD;
        assert_eq!(checked_div_wad(b, 1), Ok(b * WAD));
        // Divisor of -1 with a large negative quotient stays in range.
        assert_eq!(checked_div_wad(-WAD, -1), Ok(WAD * WAD));
    }

    #[test]
    fn checked_div_wad_overflow_and_zero_divisor() {
        // A zero divisor is DivisionByZero for every numerator, as the typed API defines.
        assert_eq!(checked_div_wad(WAD, 0), Err(ContractError::DivisionByZero));
        assert_eq!(checked_div_wad(0, 0), Err(ContractError::DivisionByZero));
        assert_eq!(
            checked_div_wad(i128::MAX, 0),
            Err(ContractError::DivisionByZero)
        );
        assert_eq!(
            checked_div_wad(i128::MIN, 0),
            Err(ContractError::DivisionByZero)
        );
        // The WAD-scaled quotient does not fit in i128.
        assert_eq!(checked_div_wad(i128::MAX, 1), Err(ContractError::Overflow));
        assert_eq!(checked_div_wad(i128::MIN, 1), Err(ContractError::Overflow));
        assert_eq!(
            checked_div_wad(i128::MAX, WAD / 2),
            Err(ContractError::Overflow)
        );
        // One past the largest fitting dividend (quotient = dividend * WAD).
        assert_eq!(
            checked_div_wad(i128::MAX / WAD + 1, 1),
            Err(ContractError::Overflow)
        );
        assert_eq!(
            checked_div_wad(i128::MIN / WAD - 1, 1),
            Err(ContractError::Overflow)
        );
        // Dividing by WAD returns the dividend unchanged, even at the extremes.
        assert_eq!(checked_div_wad(i128::MAX, WAD), Ok(i128::MAX));
        assert_eq!(checked_div_wad(i128::MIN, WAD), Ok(i128::MIN));
    }

    #[test]
    fn checked_div_wad_sign_and_rounding() {
        // Positive quotient truncates: WAD / 3 -> WAD/3.
        assert_eq!(checked_div_wad(WAD, 3 * WAD), Ok(WAD / 3));
        // Negative quotient truncates toward zero: -(WAD/3), not -(WAD/3)-1.
        assert_eq!(checked_div_wad(-WAD, 3 * WAD), Ok(-(WAD / 3)));
        // Negative divisor flips the sign.
        assert_eq!(checked_div_wad(WAD, -WAD), Ok(-WAD));
        assert_eq!(checked_div_wad(-WAD, -WAD), Ok(WAD));
        // Exact negative result stays exact.
        assert_eq!(checked_div_wad(-2 * WAD, WAD), Ok(-2 * WAD));
        // The most negative reachable dividend divided by -1 stays in range.
        let b = i128::MIN / WAD;
        assert_eq!(checked_div_wad(b, -1), Ok(-(b * WAD)));
    }
}
