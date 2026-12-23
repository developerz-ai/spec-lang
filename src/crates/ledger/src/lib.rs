//! What a project commits beside its source, for the toolchain to read back:
//! `spec-lang.lock`, a [`Lock`], and `spec-lang.ledger`, a [`Ledger`].

mod evidence;
mod lock;

pub use evidence::{Ledger, Level, Row, With};
pub use lock::Lock;
