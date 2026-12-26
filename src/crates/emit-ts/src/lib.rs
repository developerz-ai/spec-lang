//! The TypeScript-on-Bun printer of `spec-lang build` (decision 009): the LIR of any program to a Bun project in strict
//! TypeScript, with a small runtime of its own (`runtime/`) and, for an app, the runtimes of its libraries from
//! `libs/<name>/real/ts/`. It knows TypeScript and its runtime, never a program or a library by name. See `README.md`
//! in this crate.

mod app;
mod checks;
mod code;
mod decl;
mod drawn;
mod file;
mod kernel;
mod layout;
mod machine;
mod module;
mod names;
mod out;
mod patterns;
mod pending;
mod plan;
mod pretend;
mod program;
mod project;
mod runtime;
mod support;
mod types;
mod worlds;

use file::Printed;
use pending::PENDING;
use plan::Plan;
use spec_lang_diag::Diag;
use spec_lang_emit::Project;
use spec_lang_lir::pending::refuse;
use spec_lang_lir::plan::Need;
use spec_lang_lir::{Lir, OutFile, Printer, TestsMode};

/// The printer `spec-lang build` finds by target.
#[derive(Debug)]
pub struct TypeScript;

/// The printer the command line lists.
pub static PRINTER: TypeScript = TypeScript;

impl Printer for TypeScript {
    fn targets(&self) -> &'static [&'static str] {
        &["ts", "bun"]
    }

    /// An app in which something waits: its libraries' runtimes perform it (`libs/cli/real/ts/waits/`).
    fn takes(&self) -> &'static [Need] {
        &[Need::Kernel]
    }

    fn tests(&self, lir: &Lir, _mode: &TestsMode) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        let plan = Plan::new(lir, false);
        let mut files = Project::new();
        project::common(&mut files, "spec-lang-checks", "the program's checks");
        project::sources(&mut files, program(&plan)?, &plan.lir.checks)?;
        project::finish(files)
    }

    fn app(&self, lir: &Lir, app: &str) -> Result<Vec<OutFile>, Vec<Diag>> {
        refuse(lir, PENDING)?;
        let plan = Plan::new(lir, true);
        app::project(&plan, app, program(&plan)?)
    }
}

/// The program's code and its checks: every module, the machine, the program as data, the tests; or everything that
/// cannot be printed, each at its place.
fn program(plan: &Plan<'_>) -> Result<Vec<Printed>, Vec<Diag>> {
    let mut printed = Vec::new();
    for m in plan.modules() {
        printed.push(module::module_file(plan, m));
        printed.extend(checks::test_file(plan, m));
    }
    printed.extend(patterns::patterns_file(plan));
    printed.push(machine::machine_file(plan));
    printed.push(program::program_file(plan));
    printed.push(pretend::pretend_file(plan));
    printed.push(checks::checks_file(plan));

    let mut files = Vec::new();
    let mut errors = drawn::refused(plan);
    for file in printed {
        match file {
            Ok(f) => files.push(f),
            Err(found) => errors.extend(found),
        }
    }
    if errors.is_empty() { Ok(files) } else { Err(errors) }
}
