//! What a run of checks draws on besides the program itself. The engine's
//! test runner and the LIR evaluator share it, so that both draw the same
//! numbers from the same seeds; how a *value of a type* is drawn stays
//! written in each, which is what makes their agreement evidence.
//!
//! | Module | Holds |
//! |---|---|
//! | [`automaton`] | a pattern over text, compiled |
//! | [`rng`] | SplitMix64, and the seed of a numbered run |
//! | [`draw`] | an `Int` and a `Text` |
//! | [`choice`] | what happens next in a trace |
//! | [`beside`] | where the second of two traces goes its own way |
//! | [`config`] | how much is sampled |
//! | [`digest`] | what a passing check saw, as one hash |
//! | [`fitting`] | the texts that patterns and a size leave, and draws of them |
//! | [`fresh`] | the identities a program makes |
//! | [`kept`] | what the steps of a trace hold, and when it is too much |
//! | [`list`] | a list whose copies share what they hold |
//! | [`outcome`] | what a check is when its runs ended differently |
//! | [`parallel`] | numbered runs over threads, merged by number |
//! | [`room`] | how large a value gets |
//! | [`stack`] | the thread an evaluation runs on, and how deep it may nest |
//! | [`stopwatch`] | how long a check took, on hosts with a clock |
//! | [`table`] | a sorted map whose copies share what they hold |
//! | [`turns`] | how much may follow one call |

pub mod automaton;
pub mod beside;
pub mod choice;
pub mod config;
pub mod digest;
pub mod draw;
pub mod fitting;
pub mod fresh;
pub mod kept;
pub mod list;
pub mod memo;
pub mod outcome;
pub mod parallel;
pub mod ring;
pub mod rng;
pub mod room;
pub mod stack;
pub mod stopwatch;
pub mod table;
pub mod turns;

pub use automaton::Automaton;
pub use config::Config;
pub use digest::{Digest, Record};
pub use fitting::{Fitting, Walk};
pub use list::List;
pub use memo::Memo;
pub use outcome::Weight;
pub use rng::{Rng, seed_for};
pub use stopwatch::Stopwatch;
