//! An address.

use super::{Show, text};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Url(pub String);

impl Show for Url {
    fn show(&self) -> String {
        format!("url{}", text::quote(&self.0))
    }
}
