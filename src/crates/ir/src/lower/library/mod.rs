//! Libraries and words: finding `libs/<name>/`, what its files may hold, and what a word written in a program means.
//!
//! Nothing here knows a library by name: every note, trigger, handler and app shape comes from the files, and a word a
//! program declares goes the same way.

mod find;
mod uses;
mod words;

pub(crate) use find::{LibSource, find_libraries, searched};
pub(crate) use words::{Role, form};
