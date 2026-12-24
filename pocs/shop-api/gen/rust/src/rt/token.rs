//! A text that nobody can guess.

use super::data::{AsData, Data};
use super::{Show, text};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Token(pub String);

impl Show for Token {
    fn show(&self) -> String {
        format!("Token({})", text::quote(&self.0))
    }
}

impl AsData for Token {
    fn to_data(&self) -> Data {
        Data::Text(self.0.clone())
    }
    fn from_data(d: &Data) -> Option<Self> {
        String::from_data(d).map(Token)
    }
}
