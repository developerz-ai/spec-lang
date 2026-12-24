//! The interpreter behind the playground (`play/`): the engine of
//! `spec-lang test`, driven one declaration at a time, answering in JSON.
//!
//! | Module | Holds |
//! |---|---|
//! | [`session`] | an open program: load, check, lint, then run one declaration |
//! | [`replay`] | a test or a counterexample as steps: call, reply, world after |
//! | [`explain`] | why a law is false on a trace: the innermost claim and its two sides |
//! | [`breaks`] | small wrong edits to a program, and whether a check catches one |
//! | [`mends`] | small edits that make a red check green and break nothing |
//! | `trial` | a program with one edit, against the checks that could say something else with it |
//! | [`shape`] | the JSON of places, diagnostics, values and worlds |
//! | `boundary` | what WebAssembly exports |
//!
//! The types of the JSON are written once more, for the page, in
//! `play/src/engine/protocol.ts`; `play/bin/check` compares the two on every example.

mod boundary;
pub mod breaks;
pub mod explain;
pub mod mends;
pub mod replay;
pub mod session;
pub mod shape;
mod trial;

pub use session::Session;
