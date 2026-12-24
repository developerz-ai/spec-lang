//! The Ruby printer of `spec-lang build` (`docs/decisions/009-one-compiler-any-language.md`): a program's
//! LIR as a Ruby project over a small runtime (`prelude/`), and an app's libraries' runtimes from
//! `libs/<name>/real/ruby/`. It knows Ruby and that runtime; it names no program and no library.

mod answers;
mod app;
mod checks;
mod code;
mod decls;
mod drawn;
mod expr;
mod file;
mod gen_;
mod names;
mod pattern;
mod patterns;
mod pending;
mod prim;
mod program;
mod project;
mod runtime;
mod schedule;
mod stmt;
mod types;

use pending::PENDING;
use spec_lang_diag::Diag;
use spec_lang_lir::pending::refuse;
use spec_lang_lir::plan::Need;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};

/// The printer for `@target(ruby)`.
#[derive(Debug)]
pub struct Ruby;

/// The one instance `spec-lang build` lists.
pub static PRINTER: Ruby = Ruby;

impl Printer for Ruby {
    fn targets(&self) -> &'static [&'static str] {
        &["ruby"]
    }

    /// An app in which something waits: its libraries' runtimes perform it (`libs/cli/real/ruby/lib/libs/cli/waits/`).
    fn takes(&self) -> &'static [Need] {
        &[Need::Kernel]
    }

    fn tests(&self, lir: &Lir, _mode: &TestsMode) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        drawn::refuse(lir)?;
        let g = gen_::Gen::new(lir);
        project::finish(project::base(&g).map_err(|d| vec![d])?)
    }

    fn app(&self, lir: &Lir, app: &str) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        drawn::refuse(lir)?;
        let g = gen_::Gen::new(lir);
        app::project(&g, app)
    }
}

pub(crate) fn id32(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}
