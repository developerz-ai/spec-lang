//! Decimals of a fixed scale, kept as the number of their last unit: `19.90` is `Decimal::<2>(1990)`.

use super::{Int, Show};

/// `S` digits after the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Decimal<const S: u32>(pub Int);

impl<const S: u32> Show for Decimal<S> {
    fn show(&self) -> String {
        text(self.0, S)
    }
}

/// `n / 10^scale` with all its digits: `19.90`, `-0.05`.
pub fn text(n: Int, scale: u32) -> String {
    let (sign, scale) = (if n < 0 { "-" } else { "" }, scale as usize);
    let digits = format!("{:0>1$}", n.unsigned_abs(), scale + 1);
    let (whole, part) = digits.split_at(digits.len() - scale);
    if part.is_empty() { format!("{sign}{whole}") } else { format!("{sign}{whole}.{part}") }
}
