//! `lo..=hi` over an ordered type that is no `Int`: `40ms..=60ms`.

use super::Show;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval<T> {
    pub lo: T,
    pub hi: T,
    pub inclusive: bool,
}

impl<T: Ord> Interval<T> {
    pub fn has(&self, x: &T) -> bool {
        self.lo <= *x && if self.inclusive { *x <= self.hi } else { *x < self.hi }
    }
}

impl<T: Show> Show for Interval<T> {
    fn show(&self) -> String {
        format!("{}{}{}", self.lo.show(), if self.inclusive { "..=" } else { "..<" }, self.hi.show())
    }
}
