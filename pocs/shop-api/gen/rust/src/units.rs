//! The units the program counts in: a number with one is of a type of its own.

use crate::rt::{self, Int, Show};

/// Numbers with 2 digits after the point, in `EUR`: how many of the last digit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Eur(pub Int);

impl Show for Eur {
    fn show(&self) -> String {
        format!("{}EUR", rt::decimal::text(self.0, 2))
    }
}
