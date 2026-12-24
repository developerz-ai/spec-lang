//! The spec-lang interpreter: it runs the resolved program ([`spec_lang_ir`])
//! to check it, never to ship it.
//!
//! * [`value::Value`]: immutable values with shared structure; `Map` and
//!   `Set` are ordered, so iteration is ascending and the same everywhere.
//! * [`world::World`]: the value of every `state`, and what is under way
//!   between commits. Forking a world copies a vector of shared roots.
//! * [`Interp`]: evaluation. A rule called from outside runs atomically: on a
//!   failure the world and the state of every library pretend (the lines
//!   `out.line` sent) are restored.
//! * `Int` is `i128`; a result outside it stops evaluation with `E-RUNTIME`
//!   instead of wrapping. The language says unbounded; this is the engine's limit.

pub mod conform;
pub mod display;
mod error;
mod eval;
pub mod fill;
mod filled;
mod interp;
pub mod machine;
mod memo;
mod rows;
mod stdlib;
pub mod value;
pub mod watch;
pub mod world;

pub use error::{Halt, Halted, MISSING, Missed};
pub use eval::{Env, Flow, Key};
pub use interp::{Interp, Outcome};
pub use value::{Closure, Dec, Event, Failure, RangeValue, Snapshot, Source, Step, Tail, Trace, Value};
pub use world::{Drawn, World};
