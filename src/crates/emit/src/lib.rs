//! What the printers share. A printer is `emit-<language>`: it reads the LIR and [`spec_lang_lir::facts`], takes from
//! here everything that is the same in any language, and keeps the spelling. `README.md` is its guide.
//!
//! * [`text`]: printed code with its precedence.
//! * [`names`]: cases, reserved words, names that must differ.
//! * [`scope`]: the locals of one body.
//! * [`library`]: the runtimes an app's libraries have for one language.
//! * [`model`]: an app as data: its types, rules, `fn`s, states.
//! * [`gate`]: what every printed `bin/check` asks.
//! * [`project`]: a project's files, and where a declaration is written.
//! * [`marks`], [`provenance`]: which printed lines come from which declaration.

mod doors;
mod errors;
pub mod gate;
pub mod library;
pub mod marks;
pub mod model;
mod paths;
pub mod project;
pub mod provenance;
mod real;
mod schema;
pub mod scope;
pub mod text;
mod word;

pub use doors::declared;
pub use library::{Forgets, Manual, Runtime, Runtimes, stand_ins};
pub use model::{AppModel, Wanted};
pub use project::Project;
pub use scope::Scopes;
pub use spec_lang_lir::names;
pub use text::Text;
