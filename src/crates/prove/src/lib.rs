//! What a program claims of its values, proven or refuted: `spec-lang prove`.
//!
//! A type says what a value is (`0..=100`, `Text[1..=60]`, `Pair where self.lo <= self.hi`), an operation needs what it
//! needs, an index may not be there. Each place where that matters is a [`claim::Claim`] here, and [`run::prove`] says
//! of each whether it holds in every run.
//!
//! | Module | Does | Trusted |
//! |---|---|---|
//! | `encode` `term` `sorts` `value` | a body as terms, with its claims and what is known before each | yes, and audited |
//! | `solve` | looks for a certificate; `slice.rs` hands the kernel its problem | the slice |
//! | `spec-lang-proof` | checks the certificate | yes: decision 010 |
//! | `model` `audit` `draw` | holds the terms against runs of the evaluator, and tries to break every claim | no |
//! | `fill` | makes a run's input of what the search leaves open | no |
//! | `run` | one declaration after the other | that "proven" takes all three |
//! | `rests` | the promises a proof leans on that are not proven | no |
//! | `law` | the laws, each step of each rule | the same |

pub mod audit;
pub mod claim;
mod copies;
pub mod draw;
pub mod encode;
mod fill;
pub mod law;
pub mod model;
pub mod rests;
pub mod run;
pub mod solve;
pub mod sorts;
mod stops;
pub mod term;
mod unasked;
pub mod value;
mod words;

/// The version of the checker of certificates, and of the terms it is asked about.
pub const KERNEL: u32 = spec_lang_proof::VERSION;
pub const ENCODE: u32 = encode::VERSION;
