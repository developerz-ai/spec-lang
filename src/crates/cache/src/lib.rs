//! What a check gave, kept until something it was evaluated from changes.
//!
//! A run is a pure function of what it reads, so an unchanged [`Key`] means an
//! unchanged result. The key is computed before the run, from everything the
//! check could read: the declarations it names, through whatever they name,
//! those it draws on without a name ([`spec_lang_testing::Reads`]), the
//! libraries, the settings its kind samples by, and [`ENGINE`]. What a key
//! covers too much of costs a run; what it left out would be a stale pass.
//!
//! What the check stage evaluates is known the same way ([`values`]).
//!
//! A pass counts for the binary that got it and for no other, whatever the two were built from.
//!
//! Only passes are looked up by key. A failure keeps its counterexample
//! ([`Shelf::Open`]), which the next run of the check tries before it searches.
//!
//! The files are the user's, never the project's ([`Cache::of_user`]), and any
//! number of processes share them without a lock: an entry is written whole or
//! not at all, and never changed. One that is damaged is an entry that is not
//! there.

mod key;
mod near;
mod open;
mod replay;
mod run;
mod store;
mod turned;
mod values;

pub use key::{Key, Keys};
pub use replay::{Replayed, replay};
pub use run::{Cost, Follow, Hears, Runs, State, Store, Tested, run, run_heard, watched};
pub use spec_lang_testing::Stops;
pub use store::{Cache, Shelf, Trouble};
pub use values::values;

/// The hash of all that makes a verdict but the program: this toolchain's sources and the compiler that built it.
pub const ENGINE: &str = env!("SPEC_LANG_ENGINE");
