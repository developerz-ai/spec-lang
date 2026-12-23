//! The proof kernel, the part of spec-lang that has to be right.
//!
//! `proven` means exactly this: [`check`] accepted a certificate for the
//! claim. Nothing here searches. A solver finds a [`Cert`] by any means it
//! likes and is trusted with nothing; this crate replays it.
//!
//! **What an accepted certificate says.** For a [`Problem`] with hypotheses
//! `h1..hn` and goal `g`, every interpretation that makes `h1..hn` true makes
//! `g` true. An interpretation gives
//!
//! * `Bool` and `Int` their usual values, `Int` unbounded;
//! * each `Opaque` sort any set that is not empty and in which different
//!   [`Op::Lit`]s are different members;
//! * a data sort the finite trees its constructors build;
//! * `Map(K, V)` the finite maps, and at an absent key a value that depends on
//!   the key and the sort only; `Seq(E)` the finite sequences;
//! * every [`Op::Var`] any value of its sort, every [`Op::App`] any function.
//!
//! The kernel does not say that the terms describe the program: that is the
//! encoder's part, and it is defended elsewhere.
//!
//! **Why it holds.** A certificate is a tableau: a [`Branch`] starts with the
//! hypotheses and the negated goal, a step adds one fact, and every branch
//! must end in a contradiction. The invariant is one sentence: *an
//! interpretation that makes every fact of a branch true still does after a
//! step, on at least one of the branches the step leaves, once the step's
//! fresh variable is given a suitable value.* Each rule in `rule.rs` and
//! `closure.rs` says why it keeps that. A closed branch has no such
//! interpretation, so when all are closed the start had none either.
//!
//! **What a hostile certificate can do.** Be refused. No function here
//! recurses, arithmetic is checked, an id is looked up and never assumed, and
//! a term is sorted when it enters a [`Bank`]. What a step can multiply is
//! counted against a [`Budget`]; the rest is in proportion to the size of the
//! certificate. The problem is not counted: it comes from the encoder.
//!
//! **What a refusal says.** Nothing about the goal. The certificate is wrong,
//! or it was not checked to the end ([`Fault::Budget`]).
//!
//! | File | Holds |
//! |---|---|
//! | `term.rs` | sorts, operators with their meaning, the bank |
//! | `budget.rs` | what is counted, and the default |
//! | `build.rs` | shorthands to write terms |
//! | `open.rs` | a binder's body at given values |
//! | `linear.rs` | sums of integer facts |
//! | `closure.rs` | what follows from equalities alone |
//! | `rule.rs` | every rule that adds a fact |
//! | `cert.rs` | the shape of a certificate |
//! | `check.rs` | the branch, and the loop that replays |
//!
//! `tests/model.rs` evaluates every rule in the interpretations above over
//! small domains. A rule that has no test there does not belong here.

mod budget;
mod build;
mod cert;
mod check;
mod closure;
mod fault;
mod linear;
mod open;
mod rule;
mod term;

pub use budget::Budget;
pub use cert::{Cert, Closing, FactId, Problem, Rule, Step, Used};
pub use check::{Branch, Mark, check};
pub use closure::Closure;
pub use fault::{Fault, Rejected};
pub use term::{Bank, ConId, Op, Sort, SortId, Term, TermId};

/// The kernel's version, part of every `proven` row as `kernel@VERSION`.
/// `version.lock` pairs it with a hash of `src/`, and a test compares them.
pub const VERSION: u32 = 2;
