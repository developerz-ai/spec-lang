//! The C++23 printer of `spec-lang build` (`docs/decisions/009-one-compiler-any-language.md`).
//!
//! [`Cpp`] prints any lowered program: one header and one source per module, `program::Machine` (the
//! world, the handlers, the atomic step), a runtime prelude, and the program's checks as an executable.
//! It knows C++ and its own runtime; a library's runtime comes from `libs/<name>/real/cpp/`.

mod app;
mod checks;
mod decls;
mod drawn;
mod emit;
mod family;
mod machine;
mod names;
mod patterns;
mod pending;
mod project;
mod reach;
mod seen;
mod waits;

use decls::Unit;
use emit::Gen;
use pending::PENDING;
use project::file;
use spec_lang_diag::Diag;
use spec_lang_emit::project::Project;
use spec_lang_lir::pending::refuse;
use spec_lang_lir::program::StateRole;
use spec_lang_lir::{Keeps, Lir, OutFile, Printer, TestsMode};
use std::collections::BTreeMap;

/// The C++ printer.
pub struct Cpp<'k> {
    /// What `clang-format` gave before.
    keeps: Option<&'k dyn Keeps>,
}

impl std::fmt::Debug for Cpp<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cpp").finish_non_exhaustive()
    }
}

/// The one instance `spec-lang build` lists.
pub static PRINTER: Cpp<'static> = Cpp { keeps: None };

/// A project before `clang-format`: the C++ generated for the program, and the files that stay as they are.
struct Printed {
    units: Vec<Unit>,
    plain: Vec<OutFile>,
}

/// Refuses a program that holds what this printer does not print.
fn printable(lir: &Lir) -> Result<(), Vec<Diag>> {
    refuse(lir, PENDING)?;
    let undrawn = drawn::refused(lir);
    if undrawn.is_empty() { Ok(()) } else { Err(undrawn) }
}

/// The program's own code: its modules, the machine, the foreign declarations, the checks.
fn code(g: &Gen<'_>, real_foreign: bool) -> Vec<Unit> {
    let used = reach::variant_fields(g.lir);
    let (mut units, mut heads) = (Vec::new(), BTreeMap::new());
    for m in &g.lir.modules {
        let (own, needs) = decls::module(g, m.id, &used);
        units.extend(own);
        heads.insert(m.id, needs);
    }
    decls::no_circle(g, heads);
    units.extend(patterns::patterns(g.lir));
    units.extend(machine::machine(g));
    units.extend(waits::waits(g));
    units.extend(machine::foreign(g, real_foreign));
    units.push(checks::checks(g));
    units
}

/// The program's code and the runtime it needs.
fn program(g: &Gen<'_>, real_foreign: bool) -> Printed {
    let units = code(g, real_foreign);
    let mut plain: Vec<OutFile> = project::runtime_files(project::RUNTIME).collect();
    plain.extend(g.families().into_iter().flat_map(|f| project::runtime_files(f.files())));
    plain.extend(project::runtime_files(project::TEST_RUNTIME));
    if reach::uses_prim(g.lir, spec_lang_lir::Prim::TextLower) {
        plain.push(project::lower_table());
    }
    plain.push(file(".clang-format", project::STYLE));
    plain.push(file(".gitignore", "build/\nbuild.log\n"));
    Printed { units, plain }
}

/// What printing refused, if anything.
fn refused(g: &Gen<'_>) -> Result<(), Vec<Diag>> {
    let errors = std::mem::take(&mut *g.errors.borrow_mut());
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

fn finish(
    g: &Gen<'_>,
    printed: Printed,
    keeps: Option<&dyn Keeps>,
    rest: impl FnOnce(&mut Project),
) -> Result<Vec<OutFile>, Vec<Diag>> {
    refused(g)?;
    let mut project = Project::new();
    project.extend(project::formatted(g, printed.units, keeps)?);
    project.extend(printed.plain);
    rest(&mut project);
    project.finish()
}

impl Printer for Cpp<'_> {
    fn targets(&self) -> &'static [&'static str] {
        &["cpp"]
    }

    fn tests(&self, lir: &Lir, _mode: &TestsMode) -> Result<Vec<OutFile>, Vec<Diag>> {
        printable(lir)?;
        let g = Gen::new(lir);
        finish(&g, program(&g, false), self.keeps, |project| {
            project.add(project::cmake_checks(project));
            project.add(project::test_script());
        })
    }

    /// One runtime library and one precompiled header for all of them. The generated code is not formatted: only a
    /// compiler reads it.
    fn batch(&self, programs: &[(&str, &Lir)]) -> Result<Vec<OutFile>, Vec<Diag>> {
        let mut project = project::batch_shared();
        let mut errors = Vec::new();
        for (name, lir) in programs {
            if let Err(e) = printable(lir) {
                errors.extend(e);
                continue;
            }
            let g = Gen::new(lir);
            let units = code(&g, false);
            match refused(&g) {
                Ok(()) => {
                    for u in units {
                        let text = g.unmarked(&u.text).map_err(|why| vec![Diag::load(format!("{}: {why}", u.path))])?;
                        project.text(format!("{name}/{}", u.path), text.text);
                    }
                }
                Err(e) => errors.extend(e),
            }
        }
        if errors.is_empty() { project.finish() } else { Err(errors) }
    }

    fn app(&self, lir: &Lir, app: &str) -> Result<Vec<OutFile>, Vec<Diag>> {
        printable(lir)?;
        if let Some(kept) = lir.states.iter().find(|s| s.role == StateRole::Kernel) {
            let what =
                "the C++ printer does not print an app in which something waits, falls due or is known by its key";
            return Err(vec![Diag::unsupported(kept.info.span, what)]);
        }
        app::app(lir, app, self.keeps)
    }

    fn keeping<'k>(&self, keeps: &'k dyn Keeps) -> Option<Box<dyn Printer + 'k>> {
        Some(Box::new(Cpp { keeps: Some(keeps) }))
    }
}
