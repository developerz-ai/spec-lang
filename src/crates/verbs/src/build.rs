//! `build`: a program as source of another language. It runs no test; `test` is the gate before a build.
//!
//! * [`apps`]: each app, by the printer its `@target` names;
//! * [`tests`]: the program's checks as a project of one language, whose `bin/test` runs them (decision 009).
//!
//! [`crate::batch`] prints the checks of many programs, for many languages.

use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, files};
use spec_lang_cache::Store;
use spec_lang_diag::Diag;
use spec_lang_emit::{Forgets, forgets};
use spec_lang_ir::{AppDecl, Program};
use spec_lang_lir::{Keeps, Lir, OutFile, Printer, TestsMode, lower, plan};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use spec_lang_world::parallel::each;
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

    /// A build keeps everything the program asks for, or is refused.
    pub(crate) fn meets(self, asked: &[plan::Asked]) -> Result<(), Vec<Diag>> {
        plan::refuse(asked, self.name, self.printer.takes())
    }

    /// What the printer prints with these results of other tools at hand.
    fn with<T>(self, keeps: &dyn Keeps, print: impl FnOnce(&dyn Printer) -> T) -> T {
        print(self.printer.keeping(keeps).as_deref().unwrap_or(self.printer))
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
    /// The command of an app that a shell starts, in `dir`, once `bin/build` has made it: `dist/stamps`.
    pub starts: Option<String>,
    /// What an app has written is gone when it ends: no mistake, and seldom meant.
    pub forgets: Option<Forgets>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// An app, by its whole name.
    App(String),
    /// The program's checks, for the target of this name.
    Tests(&'static str),
}

/// What the tools of a printer gave, among the results of the checks.
struct Texts<'s>(&'s Store);

impl Keeps for Texts<'_> {
    fn known(&self, from: &[&[u8]]) -> Option<String> {
        self.0.known(from)?.as_str().map(String::from)
    }

    fn keep(&self, from: &[&[u8]], text: &str) {
        self.0.keep(from, text);
    }
}

/// Print every app, each into a directory of its name under `out`; or the one app `wanted`, into `out` itself.
/// The error is that there is no such app.
pub fn apps(loaded: &Loaded<Checked>, wanted: Option<&str>, out: &Path, store: &Store) -> Result<Built, String> {
    let p = &loaded.program.prog;
    let is_wanted = |a: &&AppDecl| wanted.is_none_or(|n| n == a.info.name || n == p.qualified(&a.info));
    let apps: Vec<&AppDecl> = p.apps.iter().filter(is_wanted).collect();
    if apps.is_empty() {
        return Err(no_app(p, wanted));
    }
    let lir = match lower(&loaded.program) {
        Ok(lir) => lir,
        Err(errors) => return Ok(Built { errors, ..Built::default() }),
    };
    let printed = each(&apps, 1, |app| print_app(&lir, app, p.qualified(&app.info), store));
    let mut built = Built::default();
    for (app, files) in apps.iter().zip(printed) {
        let dir = if wanted.is_some() { out.to_path_buf() } else { out.join(&app.info.name) };
        let (files, forgets) = files.map_or_else(|errors| (Err(errors), None), |(files, f)| (Ok(files), f));
        built.add(
            Output { starts: start_of(app), forgets, ..Output::of(What::App(p.qualified(&app.info)), dir) },
            files,
        );
    }
    Ok(built)
}

/// Where `bin/build` of its language puts a command.
fn start_of(app: &AppDecl) -> Option<String> {
    let dir = match Target::named(app.target.as_deref()?).ok()?.first_name().name {
        "ts" => "dist",
        "rust" => "target/release",
        "ruby" => "exe",
        "cpp" => "build",
        _ => return None,
    };
    Some(format!("{dir}/{}", app.note("bin")?.text("name")?))
}

fn no_app(p: &Program, wanted: Option<&str>) -> String {
    let names: Vec<&str> = p.apps.iter().map(|a| a.info.name.as_str()).collect();
    match wanted {
        Some(n) if !names.is_empty() => format!("the program has no app {n}: it has {}", names.join(", ")),
        _ => "the program has no app: `@target(ts) app Name(rules: [..]);` says which rules make one, and in which \
              language"
            .into(),
    }
}

type Printed = (Vec<OutFile>, Option<Forgets>);

fn print_app(lir: &Lir, app: &AppDecl, name: String, store: &Store) -> Result<Printed, Vec<Diag>> {
    let target = app.target.as_deref();
    match Target::named(target.unwrap_or("")) {
        Ok(t) => {
            let manifest = lir.apps.iter().find(|a| a.name == app.info.name);
            t.meets(&plan::needs(lir, manifest))?;
            let files = t.with(&Texts(store), |printer| printer.app(lir, &app.info.name))?;
            Ok((files, manifest.and_then(|app| forgets(lir, app, t.first_name().name))))
        }
        Err(names) => Err(vec![
            Diag::error(
                "E-NOTE-ARG",
                app.info.name_span,
                match target {
                    Some(target) => format!("no printer for `@target({target})`: {names}"),
                    None => format!("an app says which language it is printed in, `@target(ts)`: {names}"),
                },
            )
            .with_decl(name),
        ]),
    }
}

/// Print the program's checks for one language.
pub fn tests(loaded: &Loaded<Checked>, target: Target, out: &Path, store: &Store) -> Built {
    let mut built = Built::default();
    let files = lower(&loaded.program).and_then(|lir| {
        target.meets(&plan::needs(&lir, None))?;
        target.with(&Texts(store), |printer| printer.tests(&lir, &TestsMode::default()))
    });
    built.add(Output::of(What::Tests(target.name), out.to_path_buf()), files);
    built
}

impl Output {
    /// One of which nothing is written yet.
    fn of(what: What, dir: PathBuf) -> Output {
        Output { what, dir, written: Written::default(), starts: None, forgets: None }
    }
}

impl Built {
    fn add(&mut self, output: Output, files: Result<Vec<OutFile>, Vec<Diag>>) {
        match files.and_then(|files| files::write(&output.dir, &files)) {
            Ok(written) => self.outputs.push(Output { written, ..output }),
            Err(errors) => self.errors.extend(errors),
        }
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let output = |o: &Output| {
            let what = match &o.what {
                What::App(name) => Object::new().set("app", name),
                What::Tests(target) => Object::new().set("tests", *target),
            };
            let what = what.set("dir", o.dir.display().to_string());
            let what = what.set("files", o.written.files).set("changed", o.written.changed);
            let forgets = o.forgets.as_ref();
            what.set_opt("starts", o.starts.as_ref())
                .set_opt("forgets", forgets.map(|f| f.states.iter().map(String::as_str).collect::<Json>()))
                .set_opt("keptBy", forgets.map(|f| &f.kept_by))
        };
        let result = Object::new().set("outputs", self.outputs.iter().map(output).collect::<Json>());
        let diagnostics = Diagnostics::of(&self.errors, &loaded.program.prog.sources);
        Reply::about(loaded, "build", self.errors.is_empty(), result, diagnostics)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use spec_lang_lir::node::ExprKind;
    use spec_lang_lir::pending::UNPRINTED;
    use spec_lang_lir::{DTy, LTy, build};

    /// A printer has a form or refuses the program: it never writes that it has nothing to write.
    #[test]
    fn no_printer_prints_a_form_it_does_not_have() {
        let one = || build::int(1, LTy::Int);
        let of_time = build::func("f", vec![build::param("x", LTy::Time, DTy::Time)], one());
        let tried = build::func("f", Vec::new(), build::node(ExprKind::TryCall(Box::new(one())), LTy::Int));
        let mut kept = build::func("f", Vec::new(), one());
        kept.memo = Some(8);
        for f in [of_time, tried, kept] {
            let lir = build::lir(vec![f], Vec::new());
            for t in Target::all() {
                match t.printer.tests(&lir, &TestsMode::default()) {
                    Err(ds) => assert!(ds.iter().all(|d| d.code == "E-UNSUPPORTED"), "{}: {ds:?}", t.name),
                    Ok(files) => {
                        let holds = |f: &OutFile| String::from_utf8_lossy(&f.bytes).contains(UNPRINTED);
                        assert!(!files.iter().any(holds), "{}", t.name);
                    }
                }
            }
        }
    }

    /// Without a form of its own there is something to print, on every printer.
    #[test]
    fn a_program_made_by_hand_is_printed() {
        let lir = build::lir(vec![build::func("f", Vec::new(), build::int(1, LTy::Int))], Vec::new());
        for t in Target::all() {
            let files = t.printer.tests(&lir, &TestsMode::default()).expect(t.name);
            assert!(files.iter().any(|f| f.path == "bin/test"), "{}", t.name);
        }
    }
}
