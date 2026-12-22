//! `build`: a program as source of another language. It runs no test; `test` is the gate before a build.
//!
//! * [`apps`]: each app, by the printer its `@target` names;
//! * [`tests`]: the program's checks as a project of one language, whose `bin/test` runs them (decision 009).
//!
//! [`crate::batch`] prints the checks of many programs, for many languages.

use crate::Loaded;
use crate::files;
use crate::reply::{Diagnostics, Reply};
use spec_lang_diag::Diag;
use spec_lang_ir::AppDecl;
use spec_lang_lir::{Lir, OutFile, Printer, lower};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::path::{Path, PathBuf};

pub use crate::files::Written;

/// The printers over the LIR, one line each.
static PRINTERS: &[&dyn Printer] = &[
    &spec_lang_emit_rust::PRINTER,
    &spec_lang_emit_ts::PRINTER,
    &spec_lang_emit_ruby::PRINTER,
    &spec_lang_emit_cpp::PRINTER,
];

/// A language to print, by any of its names.
#[derive(Clone, Copy)]
pub struct Target {
    pub name: &'static str,
    pub(crate) printer: &'static dyn Printer,
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Target").field(&self.name).finish()
    }
}

impl Target {
    /// The target called `name`, or what the targets are called.
    pub fn named(name: &str) -> Result<Target, String> {
        let one = |p: &&'static dyn Printer| {
            let name = *p.targets().iter().find(|t| **t == name)?;
            Some(Target { name, printer: *p })
        };
        PRINTERS.iter().find_map(one).ok_or_else(|| format!("one of {}", Target::names()))
    }

    /// Every name a target may be called by, for a message.
    fn names() -> String {
        PRINTERS.iter().flat_map(|p| p.targets()).copied().collect::<Vec<_>>().join(", ")
    }

    /// Every language once, by its first name.
    pub(crate) fn all() -> impl Iterator<Item = Target> {
        PRINTERS.iter().filter_map(|p| Some(Target { name: p.targets().first()?, printer: *p }))
    }

    /// The same language by its first name.
    pub(crate) fn first_name(self) -> Target {
        Target { name: self.printer.targets().first().copied().unwrap_or(self.name), ..self }
    }
}

/// What a build wrote, and why it did not write the rest.
#[derive(Debug, Default)]
pub struct Built {
    pub outputs: Vec<Output>,
    pub errors: Vec<Diag>,
}

/// One project it wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub what: What,
    pub dir: PathBuf,
    pub written: Written,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// An app, by its whole name.
    App(String),
    /// The program's checks, for the target of this name.
    Tests(&'static str),
}

/// Print every app, each into a directory of its name under `out`; or the one app `wanted`, into `out` itself.
/// The error is that there is no such app.
pub fn apps(loaded: &Loaded<Checked>, wanted: Option<&str>, out: &Path) -> Result<Built, String> {
    let p = &loaded.program.prog;
    let apps: Vec<&AppDecl> = p.apps.iter().filter(|a| wanted.is_none_or(|n| n == a.info.name)).collect();
    if apps.is_empty() {
        return Err(wanted.map_or("the program has no app".into(), |n| format!("the program has no app {n}")));
    }
    let lir = match lower(&loaded.program) {
        Ok(lir) => lir,
        Err(errors) => return Ok(Built { errors, ..Built::default() }),
    };
    let mut built = Built::default();
    for app in apps {
        let name = p.qualified(&app.info);
        let dir = if wanted.is_some() { out.to_path_buf() } else { out.join(&app.info.name) };
        built.add(What::App(name.clone()), dir, print_app(&lir, app, name));
    }
    Ok(built)
}

fn print_app(lir: &Lir, app: &AppDecl, name: String) -> Result<Vec<OutFile>, Vec<Diag>> {
    let target = app.target.as_deref().unwrap_or("");
    match Target::named(target) {
        Ok(t) => t.printer.app(lir, &app.info.name),
        Err(names) => Err(vec![
            Diag::error("E-NOTE-ARG", app.info.name_span, format!("no printer for `@target({target})`: {names}"))
                .with_decl(name),
        ]),
    }
}

/// Print the program's checks for one language.
pub fn tests(loaded: &Loaded<Checked>, target: Target, out: &Path) -> Built {
    let mut built = Built::default();
    let files = lower(&loaded.program).and_then(|lir| target.printer.tests(&lir));
    built.add(What::Tests(target.name), out.to_path_buf(), files);
    built
}

impl Built {
    fn add(&mut self, what: What, dir: PathBuf, files: Result<Vec<OutFile>, Vec<Diag>>) {
        match files.and_then(|files| files::write(&dir, &files)) {
            Ok(written) => self.outputs.push(Output { what, dir, written }),
            Err(errors) => self.errors.extend(errors),
        }
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let output = |o: &Output| {
            let what = match &o.what {
                What::App(name) => Object::new().set("app", name),
                What::Tests(target) => Object::new().set("tests", *target),
            };
            what.set("dir", o.dir.display().to_string()).set("files", o.written.files).set("changed", o.written.changed)
        };
        let result = Object::new().set("outputs", self.outputs.iter().map(output).collect::<Json>());
        let diagnostics = Diagnostics::of(&self.errors, &loaded.program.prog.sources);
        Reply::about(loaded, "build", self.errors.is_empty(), result, diagnostics)
    }
}
