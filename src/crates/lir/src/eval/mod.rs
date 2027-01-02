//! The LIR evaluator: a tree-walking evaluator of the LIR (not of the IR)
//! that runs every check of a program and reports pass, fail or blocked per
//! check, named as `spec-lang test` names it. It is the proof that lowering
//! keeps the meaning: on every program it must report what the engine
//! reports. Generation uses the engine's generator and seeds, so properties
//! and laws draw the engine's inputs (`README.md`, What is reproducible).

mod asked;
mod close;
mod conform;
mod contract;
mod expr;
mod faults;
mod follows;
mod generate;
mod heard;
#[cfg(test)]
mod indexed;
mod judge;
mod kept;
mod kernel;
mod law;
mod live;
mod machine;
mod numbers;
mod owned;
mod pair;
mod prims;
mod reach;
mod run;
pub mod show;
mod stmt;
mod task;
mod trace;
pub mod value;

pub use generate::{Draw, GenError, value as draw};
pub use heard::{Call, Callee, Heard};
#[cfg(test)]
pub(crate) use machine::TRUSTED;
pub use machine::{Env, FailedAt, Flow, Halt, Halted, Machine, Trail};
pub use reach::Around;
pub use run::{CheckOutcome, Status, at_the_given, run_all};
#[cfg(test)]
pub(crate) use run::{run_all_owning, run_all_taking};
pub use spec_lang_world::Config;
