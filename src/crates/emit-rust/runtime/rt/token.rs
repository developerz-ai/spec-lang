//! A text that nobody can guess.

use super::{Show, text};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Token(pub String);

impl Show for Token {
    fn show(&self) -> String {
        format!("Token({})", text::quote(&self.0))
    }
}
