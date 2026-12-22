//! Numbers that are exact: what a literal says, what a unit is, and the arithmetic every engine must agree on.
//!
//! | Module | Holds |
//! |---|---|
//! | `literal` | [`Num`], a number as written, and its [`Suffix`] |
//! | `units` | every unit symbol, in one table; [`UnitLit`], [`unit_expr`] |
//! | `currencies` | every [`Currency`], with its digits |
//! | `dim` | [`Dim`], the group of units |
//! | `ratio` | [`Ratio`], an exact fraction |
//! | `rounding` | [`Rounding`], the six ways back to a whole number |
//! | `float` | [`F64`], its order and its text |
//! | `word` | [`Word`], `u8` to `i64` |
//! | `date` | the calendar: a count of days as `2026-11-24` |
//!
//! An operation gives the exact answer, the correctly rounded one where its name says which rounding, or an
//! [`ArithError`]. Nothing here panics, wraps (but [`Word::wrap`], which is asked to) or drops a digit silently.
//! Where the answer fits in 128 bits it is found: steps in between are 256 bits wide.

mod currencies;
mod date;
mod dim;
mod float;
mod literal;
mod ratio;
mod rounding;
#[cfg(test)]
mod tests;
mod units;
mod wide;
mod word;

pub use currencies::Currency;
pub use date::date_text;
pub use dim::{Base, Dim, DimAtom};
pub use float::F64;
pub use literal::{Num, NumError, Suffix};
pub use ratio::Ratio;
pub use rounding::Rounding;
pub use units::{UnitLit, time_text, unit_expr};
pub use word::Word;

/// Why an operation has no answer. The first two are failures a program may handle, the others are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithError {
    DivByZero,
    /// A NaN or an infinity where only a number will do.
    NotFinite,
    /// The exact answer has a part smaller than the unit asked for.
    Inexact,
    /// The answer is past 128 bits, or past the largest `Float`.
    TooLarge,
}
