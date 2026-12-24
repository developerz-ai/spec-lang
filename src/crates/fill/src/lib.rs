//! Small bodies for a hole, found without knowing what is meant: every term of its type, by weight, from the bottom up.
//! Terms that give the same wherever a check comes to the hole are one term, the lightest of them, so what is looked at
//! are behaviours and not texts.
//!
//! | Module | Holds |
//! |---|---|
//! | `hole` | what is missing, its type and what may be read there |
//! | `ops` | the operations over those types, as text |
//! | `literals` | the numbers and texts that the program names |
//! | `form` | a text with places for other terms, and its brackets |
//! | `scratch` | the operations as functions beside the hole: the type checker keeps the right ones |
//! | `values` | each value by a number |
//! | `bank` | the terms, and what each gives in every example |
//! | `hash` | a quick hash for the tables of terms |
//! | `examples` | where the checks come to the hole, and what has to come of it |
//! | `said` | what a check says of the hole each time that it comes there |
//! | `split` | `if` and `match`: a body for some of the examples and another for the rest |
//! | `weave` | a text from the values that it shows |
//! | `plan` | what was put together, as an expression and as text |
//! | `judge` | the checks, run with a body at the hole |
//! | `search` | the order in which all that is looked at |

mod bank;
mod examples;
mod form;
mod hash;
mod hole;
mod judge;
mod literals;
mod ops;
mod plan;
mod said;
mod scratch;
mod search;
mod split;
mod values;
mod weave;

pub use hole::{Hole, Stands, holes};
pub use scratch::Scratch;
pub use search::{Body, Budget, Ended, Found, Missed, Taken, Takes, search};
