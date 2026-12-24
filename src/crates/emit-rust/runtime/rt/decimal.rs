//! Decimals of a fixed scale, kept as the number of their last unit: `19.90` is `Decimal::<2>(1990)`.

use super::data::{AsData, Data};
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

/// So many always have room in an `Int`.
const DIGITS: usize = 38;

/// `19.9` and `20` are what `19.90` and `20.00` are; a digit that has no place is none.
pub fn read(text: &str, scale: u32) -> Option<Int> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let digits = whole.strip_prefix('-').unwrap_or(whole);
    let is_number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let is_whole = is_number(digits) && (digits == "0" || !digits.starts_with('0'));
    if !is_whole
        || digits.len() + scale as usize > DIGITS
        || text.contains('.') && !is_number(part)
        || part.len() > scale as usize
    {
        return None;
    }
    format!("{whole}{part:0<width$}", width = scale as usize).parse().ok()
}

impl<const S: u32> AsData for Decimal<S> {
    fn to_data(&self) -> Data {
        Data::Text(text(self.0, S))
    }
    fn from_data(d: &Data) -> Option<Self> {
        if let Data::Text(t) = d { read(t, S).map(Decimal) } else { None }
    }
}
