//! The Rust printer over the LIR (`docs/decisions/009-one-compiler-any-language.md`).
//!
//! [`Rust::tests`] prints a whole program as a Cargo project whose `bin/test` runs every check;
//! [`Rust::app`] prints one app with the runtimes of the libraries it uses. Values are typed Rust: records
//! as structs, sums as enums, `Int` as a checked `i128`, `Text` as `String`, `Map`/`Set` as `BTreeMap`/`BTreeSet`;
//! the program's functions take the machine (`m: &mut Machine`, the world and the handlers' state) when they
//! need it. The runtime in `runtime/rt/` is copied verbatim and names no program; nothing here names a program
//! or a library.

mod app;
mod atomic;
mod batch;
mod checks;
mod code;
mod contract;
mod cx;
mod decls;
mod drawn;
mod dty;
mod expr;
mod faults;
mod kernel;
mod lints;
mod logic;
mod machine;
mod moves;
mod names;
mod pat;
mod pending;
mod picks;
mod pretend;
mod prim;
mod project;
mod seen;
mod stmt;
mod things;
mod undo;
mod value;

use pending::PENDING;
use spec_lang_diag::Diag;
use spec_lang_lir::pending::refuse;
use spec_lang_lir::plan::Need;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};

/// The Rust printer: `@target(rust)`.
#[derive(Debug)]
pub struct Rust;

/// The printer the command line lists.
pub static PRINTER: Rust = Rust;

/// The oldest Rust that builds what is printed: `File::try_lock`, by which a store is held, came with it.
pub const LEAST: [u32; 2] = [1, 89];

impl Printer for Rust {
    fn targets(&self) -> &'static [&'static str] {
        &["rust"]
    }

    /// An app in which something waits: its libraries' runtimes perform it (`libs/cli/real/rust/waits/`).
    fn takes(&self) -> &'static [Need] {
        &[Need::Kernel]
    }

    fn tests(&self, lir: &Lir, _mode: &TestsMode) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        project::tests(lir)
    }

    fn batch(&self, programs: &[(&str, &Lir)]) -> Result<Vec<OutFile>, Vec<Diag>> {
        batch::batch(programs)
    }

    fn app(&self, lir: &Lir, app: &str) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        project::app(lir, app)
    }
}
