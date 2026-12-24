//! The name of a thing: a number nobody calculates with.

use super::data::{AsData, Data};
use super::{Int, Show};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(pub Int);

impl Show for Id {
    fn show(&self) -> String {
        format!("Id({})", self.0)
    }
}

impl AsData for Id {
    fn to_data(&self) -> Data {
        Data::Int(self.0)
    }
    fn from_data(d: &Data) -> Option<Self> {
        Int::from_data(d).map(Id)
    }
}
