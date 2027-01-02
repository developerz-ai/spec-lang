//! The LIR: one typed, language-neutral lowering of a whole program
//! (`docs/decisions/009-one-compiler-any-language.md`).
//!
//! * [`lower`] turns a resolved [`spec_lang_ir::Program`] into a [`Lir`]:
//!   every expression typed, every name resolved, every library operation a
//!   named [`Prim`], rules as explicit world transitions, patterns as tests
//!   and bindings, tests and laws as data.
//! * [`expand`](mod@expand) makes states, functions and rules of what waits: events, timers, tasks, kept replies, flows.
//! * Each `app` gets a [`Manifest`]: plain data a library's runtime reads.
//! * [`eval`] runs every check of a program on the LIR, so the lowering can
//!   be judged against the engine check by check.
//! * [`facts`] is what a program's code can do, worked out once for every printer.
//! * [`pending`] is what a printer may refuse, and [`plan`] what a target may.
//! * [`build`] makes a LIR by hand, for a printer's own tests.
//! * [`print`] renders the LIR as readable text or JSON.
//! * [`names`] has cases, reserved words, names that must differ, and those of the instances.
//! * [`Printer`] is what a language's printer implements; `spec-lang build` picks one by target.
//!
//! `README.md` is the contract a printer for a new language implements.

pub mod build;
pub mod eval;
pub mod expand;
pub mod facts;
mod lower;
pub mod manifest;
mod manifest_of;
pub mod names;
pub mod node;
pub mod pending;
pub mod plan;
pub mod prim;
pub mod print;
pub mod program;
mod rewrite;
pub mod target;
mod trust;
pub mod ty;
pub mod values;
pub mod vectors;
pub mod walk;

pub use expand::expand;
pub use lower::lower;
pub use manifest::{KindUse, Manifest};
pub use manifest_of::{declared, note};
pub use prim::Prim;
pub use program::*;
pub use spec_lang_world::{Automaton, Fitting};
pub use target::{EmitSpan, Grain, Keeps, OutFile, Printer, TestsMode};
pub use ty::{ClaimId, DTy, GenericArg, LTy};
