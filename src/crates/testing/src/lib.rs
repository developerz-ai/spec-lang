//! The test engine: every `@cases` row, `test` and `law` of a program, run
//! by the interpreter and reported with how much it shows.
//!
//! | Form | Run as | Evidence |
//! |---|---|---|
//! | `@cases` on a `fn` or `test` | one call per row | `example` |
//! | `test` without parameters | its `@given` world, then its steps | `example` |
//! | `test` with parameters | parameters generated from their types, seeded, shrunk | `sampled(n)` |
//! | `law` over a `Trace[...]` | random traces of the rules it names | `sampled(n traces of up to k steps)` |
//! | `law` over values | as a `test` with parameters; without any, once | `sampled(n)`, `example` |
//!
//! Nothing here reports `proven`: sampling is never proof. Every run is
//! seeded and deterministic; the counts are in [`Config`] and in the report.

mod accepts;
mod codec;
pub mod counterexample;
mod coverage;
mod drawn;
mod faults;
mod fits;
mod found;
mod generate;
mod given;
mod growth;
mod lasted;
mod law;
mod look;
mod missing;
mod numbers;
mod owned;
mod pending;
mod plan;
mod pool;
mod premises;
mod property;
mod reach;
mod reads;
pub mod report;
mod runner;
pub mod sampler;
mod scenario;
mod seen;
mod shrink;
mod steps;
mod tail;
#[cfg(test)]
mod tests;
mod trace;
mod watched;

pub use counterexample::{Broke, BrokenPair, BrokenTrace, Counterexample, Heard, Judged, Says};
pub use coverage::{Coverage, LookedAt, Uncovered, What, covered, uncovered, undecided};
pub use found::{Found, Since};
pub use law::{Asks, Retold, RetoldStep, Said, Seen as Surveyed, Survey, retold};
pub use look::{Looked, look};
pub use pending::Pending;
pub use plan::{Check, Table, checks, checks_of, plan, rows_of};
pub use pool::Stops;
pub use premises::{Premise, Waits};
pub use reads::Reads;
pub use report::{Begun, Calls, CheckResult, Evidence, Kind, Listing, Pairs, Report, Status, Traces};
pub use runner::{Runner, run_all};
pub use sampler::{Place, Sampler, examples, reaching};
pub use seen::Seen;
pub use spec_lang_engine::display::on_one_line;
pub use spec_lang_engine::watch::{Allowance, Came, Made, Took, Ways, place};
pub use spec_lang_world::Config;
pub use steps::steps;
pub use trace::{Choice, MOST_DUE, Next, Start, Turn};
