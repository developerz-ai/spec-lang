//! The one interface every printer implements (`docs/decisions/009-one-compiler-any-language.md`).
//! `spec-lang build` lowers a program once and hands the [`Lir`] to the printer a target names.

use crate::Lir;
use crate::node::Via;
use crate::plan::Need;
use spec_lang_diag::Diag;
use spec_lang_syntax::Span;

/// One file a printer writes, relative to the output directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutFile {
    pub path: String,
    pub bytes: Vec<u8>,
    pub executable: bool,
    /// Where each printed declaration and statement comes from, by position. Empty: not recorded.
    pub spans: Vec<EmitSpan>,
}

impl OutFile {
    /// A file without a record of where it comes from.
    pub fn new(path: impl Into<String>, bytes: impl Into<Vec<u8>>, executable: bool) -> Self {
        OutFile { path: path.into(), bytes: bytes.into(), executable, spans: Vec::new() }
    }
}

/// Bytes `start..end` of a file print `source`, a part of `decl`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmitSpan {
    pub start: u32,
    pub end: u32,
    /// The declaration, by its whole name.
    pub decl: String,
    pub source: Span,
    pub grain: Grain,
    pub via: Via,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Decl,
    Stmt,
}

/// How a program's checks are printed.
#[derive(Clone, Copy, Debug, Default)]
pub struct TestsMode {
    /// A foreign body is called through its library's runtime, where a check that reaches one is otherwise blocked. A
    /// target that cannot do it does not take [`Need::Foreign`].
    pub link: bool,
}

/// What another tool made of a text for an earlier build: a formatter's work is the slowest part of some prints. Whoever
/// runs the printer keeps it.
pub trait Keeps: Sync {
    /// What was kept under `from`, which is all that the result hangs on.
    fn known(&self, from: &[&[u8]]) -> Option<String>;

    fn keep(&self, from: &[&[u8]], text: &str);
}

/// A printer for one language. It knows its language and its runtime, never a program or a library by name:
/// a library's runtime comes from `libs/<name>/real/<language>/`, found through the manifest.
pub trait Printer: Sync {
    /// The `@target(...)` names it serves, first one canonical (`["ts", "bun"]`).
    fn targets(&self) -> &'static [&'static str];

    /// What a program may ask of it beyond plain meaning: [`crate::plan`] refuses the rest.
    fn takes(&self) -> &'static [Need] {
        &[]
    }

    /// The languages of `foreign` bodies its code can call: `c`.
    fn hosts(&self) -> &'static [&'static str] {
        &[]
    }

    /// A whole program as a project whose `bin/test` runs every check and prints one JSON line per check:
    /// `{"check": "<decl path>" or "<decl path> case[<i>]", "status": "pass" | "fail" | "blocked"}`,
    /// the names and statuses `spec-lang test --json` and `spec-lang lir --eval --json` give.
    ///
    /// `bin/test --shard <i>/<n>` runs only the checks whose index `k`, counted from 0, has `k % n == i`; anything
    /// but `0 <= i < n` is a usage error, exit 2. `scripts/corpus/README.md` has the other options and the digest.
    fn tests(&self, lir: &Lir, mode: &TestsMode) -> Result<Vec<OutFile>, Vec<Diag>>;

    /// The checks of several programs, each under its own name, as one project, so that what they share is compiled
    /// once. The corpus judge builds this.
    ///
    /// - A path under `<name>/` belongs to that program and depends on nothing but it. Every other path is shared:
    ///   its bytes are the same whichever programs are in the project, so programs printed apart make one project.
    /// - `bin/build [<name>]...` compiles the named programs, or all there are, and goes on past one that fails;
    ///   it exits 0 only when each of them built.
    /// - `bin/test <name> [option]...` prints what the program's own `bin/test [option]...` prints. It compiles
    ///   nothing: `bin/build` ran before.
    ///
    /// The default is for a language with nothing to compile: the [`tests`](Printer::tests) of each program.
    fn batch(&self, programs: &[(&str, &Lir)]) -> Result<Vec<OutFile>, Vec<Diag>> {
        let mut files = vec![script("bin/build", BATCH_BUILD), script("bin/test", BATCH_TEST)];
        let mut errors = Vec::new();
        for (name, lir) in programs {
            match self.tests(lir, &TestsMode::default()) {
                Ok(own) => files.extend(own.into_iter().map(|f| OutFile { path: format!("{name}/{}", f.path), ..f })),
                Err(mut e) => errors.append(&mut e),
            }
        }
        if errors.is_empty() { Ok(files) } else { Err(errors) }
    }

    /// One app (by its declared name) as a project that builds the app's executable, with the program's checks
    /// as its own tests. A library the app uses with no runtime for this language is `E-UNSUPPORTED`.
    fn app(&self, lir: &Lir, app: &str) -> Result<Vec<OutFile>, Vec<Diag>>;

    /// This printer, with what other tools gave it before at hand. It prints the same. `None`: it asks no other tool.
    fn keeping<'k>(&self, _keeps: &'k dyn Keeps) -> Option<Box<dyn Printer + 'k>> {
        None
    }
}

const BATCH_BUILD: &str = "#!/usr/bin/env bash
# Generated by spec-lang build. Usage: bin/build [<program>]...
# This language compiles nothing ahead of a run.
";

const BATCH_TEST: &str = "#!/usr/bin/env bash
# Generated by spec-lang build. Usage: bin/test <program> [option]...
# Runs one program's checks, one JSON line each, as its own bin/test does.
set -euo pipefail
program=${1:?usage: bin/test <program> [option]...}
exec \"$(dirname \"$0\")/../$program/bin/test\" \"${@:2}\"
";

fn script(path: &str, text: &str) -> OutFile {
    OutFile::new(path, text, true)
}
