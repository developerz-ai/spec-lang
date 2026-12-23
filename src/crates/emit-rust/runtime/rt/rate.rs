//! A `Float` that an exact amount is multiplied by.

use super::exact::{self, Exact};
use super::float::Float;
use super::{Int, R, fail, overflow};

/// Its exact value; NaN and the infinities fail `NotFinite`, a part past 128 bits stops `E-RUNTIME`.
pub fn exact(rate: Float) -> R<Exact> {
    let Some(rate) = rate.finite() else { return Err(fail("NotFinite", Vec::new())) };
    // A sign, 11 bits of an exponent, 52 of digits; before these stands a 1, unless the exponent is 0.
    let bits = rate.get().abs().to_bits();
    let (exponent, digits) = (bits >> 52, bits & ((1 << 52) - 1));
    let size = Int::from(if exponent == 0 { digits } else { digits | 1 << 52 });
    let n = if rate.get() < 0.0 { -size } else { size };
    if n == 0 {
        return Ok(exact::ZERO);
    }
    // The number is `n * 2^power`.
    let power = exponent.max(1).cast_signed() - 1075;
    let twos = |n: u64| u32::try_from(n).ok().and_then(|n| 1i128.checked_shl(n)).filter(|t| *t > 0);
    if power >= 0 {
        let whole = twos(power.unsigned_abs()).and_then(|t| n.checked_mul(t)).ok_or_else(overflow)?;
        return exact::of(whole, 0);
    }
    let cut = u64::from(n.trailing_zeros()).min(power.unsigned_abs());
    exact::ratio(n >> cut.min(127), twos(power.unsigned_abs() - cut).ok_or_else(overflow)?)
}
