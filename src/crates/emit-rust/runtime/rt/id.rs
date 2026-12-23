//! The name of a thing: a number nobody calculates with.

use super::{Int, Show};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(pub Int);

impl Show for Id {
    fn show(&self) -> String {
        format!("Id({})", self.0)
    }
}
