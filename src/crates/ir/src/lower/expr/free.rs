//! The core library's free names.

/// The core free names (`docs/idea/28-standard-library.md`, How to read 3).
/// Not reserved: a parameter may take one, and then its body cannot call
/// the free one (card, Expressions).
pub(crate) const FREE_NAMES: &[&str] = &["now", "try_call", "all", "race", "timeout", "old"];
