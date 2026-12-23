//! `spec-lang build <project> [--app <name>] --out <dir>`: check the program, then hand each app to the printer
//! its `@target` names. Tests are not run here; `spec-lang test` is the gate before a build.
//! `spec-lang build <project> --target <t> --tests --out <dir>`: the whole program's checks as a project whose
//! `bin/test` runs them (decision 009).
//! `spec-lang build --batch`: the checks of many programs for many targets ([`batch`]).
//! Printers over the LIR are listed in [`PRINTERS`].

mod batch;
mod files;

use crate::output::emit;
use spec_lang_diag::Diag;
use spec_lang_ir::{AppDecl, Program};
use spec_lang_lir::{Lir, Printer};
use std::path::{Path, PathBuf};

/// The printers over the LIR, one line each.
static PRINTERS: &[&dyn Printer] = &[
    &spec_lang_emit_rust::PRINTER,
    &spec_lang_emit_ts::PRINTER,
    &spec_lang_emit_ruby::PRINTER,
    &spec_lang_emit_cpp::PRINTER,
];

const USAGE: &str = "usage: spec-lang build <project> [--app <name>] --out <dir>
       spec-lang build <project> --target <t> --tests --out <dir>
       spec-lang build --batch [<name>=]<project>... --target <t>|all... --out <dir>";

fn printer_for(target: &str) -> Option<&'static dyn Printer> {
    PRINTERS.iter().copied().find(|p| p.targets().contains(&target))
}

/// Every name a target may be called by, for a message.
fn target_names() -> String {
    PRINTERS.iter().flat_map(|p| p.targets()).copied().collect::<Vec<_>>().join(", ")
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Args {
    projects: Vec<String>,
    app: Option<String>,
    targets: Vec<String>,
    out: Option<PathBuf>,
    tests: bool,
    batch: bool,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--app" => a.app = Some(value()?),
            "--target" => a.targets.push(value()?),
            "--out" => a.out = Some(PathBuf::from(value()?)),
            "--tests" => a.tests = true,
            "--batch" => a.batch = true,
            s if s.starts_with("--") => return Err(format!("unexpected argument {s:?}")),
            s => a.projects.push(s.to_string()),
        }
    }
    Ok(a)
}

pub fn run(args: &[String]) -> u8 {
    let usage = |why: &str| {
        eprintln!("error: {why}\n{USAGE}");
        2
    };
    let a = match parse(args) {
        Ok(a) => a,
        Err(why) => return usage(&why),
    };
    let Some(out) = &a.out else { return usage("--out names the directory to write") };
    if a.batch {
        if a.app.is_some() || a.tests {
            return usage("--batch prints every program's checks: it takes no --app and no --tests");
        }
        return match batch::plan(&a.projects, &a.targets) {
            Ok(plan) => batch::run(&plan, out),
            Err(why) => usage(&why),
        };
    }
    let [project] = a.projects.as_slice() else { return usage("one project") };
    match (a.targets.as_slice(), a.tests) {
        ([], false) => apps(project, a.app.as_deref(), out),
        ([t], true) => match printer_for(t) {
            Some(p) => tests(project, t, p, out),
            None => usage(&format!("no printer for target {t:?}: one of {}", target_names())),
        },
        _ => usage("--tests and one --target go together"),
    }
}

/// The program, loaded and checked, or what is wrong with it as a person reads it.
fn load(project: &str) -> Result<Program, String> {
    let prog = spec_lang_ir::load_project(Path::new(project)).map_err(|f| f.render())?;
    let errors = spec_lang_check::check(&prog);
    if errors.is_empty() { Ok(prog) } else { Err(human(&errors, &prog)) }
}

fn human(diags: &[Diag], prog: &Program) -> String {
    diags.iter().map(|d| d.human(&prog.sources)).collect()
}

fn tests(project: &str, target: &str, printer: &dyn Printer, out: &Path) -> u8 {
    let prog = match load(project) {
        Ok(p) => p,
        Err(why) => {
            eprint!("{why}");
            return 1;
        }
    };
    let written = spec_lang_lir::lower(&prog).and_then(|lir| printer.tests(&lir)).and_then(|fs| files::write(out, &fs));
    match written {
        Ok(w) => {
            emit(&format!("{project} checks, {target}  {w} -> {}\n", out.display()));
            0
        }
        Err(ds) => {
            eprint!("{}", human(&ds, &prog));
            1
        }
    }
}

fn apps(project: &str, wanted: Option<&str>, out: &Path) -> u8 {
    let prog = match load(project) {
        Ok(p) => p,
        Err(why) => {
            eprint!("{why}");
            return 1;
        }
    };
    let apps: Vec<&AppDecl> = prog.apps.iter().filter(|a| wanted.is_none_or(|n| n == a.info.name)).collect();
    if apps.is_empty() {
        eprintln!("error: no app{} in {project}", wanted.map(|n| format!(" named {n}")).unwrap_or_default());
        return 1;
    }
    let lir = match spec_lang_lir::lower(&prog) {
        Ok(l) => l,
        Err(ds) => {
            eprint!("{}", human(&ds, &prog));
            return 1;
        }
    };
    let mut failed = false;
    for a in apps {
        let dir = if wanted.is_some() { out.to_path_buf() } else { out.join(&a.info.name) };
        match app(&prog, &lir, a).and_then(|fs| files::write(&dir, &fs)) {
            Ok(w) => emit(&format!("{}  {w} -> {}\n", prog.qualified(&a.info), dir.display())),
            Err(ds) => {
                failed = true;
                eprint!("{}", human(&ds, &prog));
            }
        }
    }
    u8::from(failed)
}

fn app(prog: &Program, lir: &Lir, app: &AppDecl) -> Result<Vec<spec_lang_lir::OutFile>, Vec<Diag>> {
    let target = app.target.as_deref().unwrap_or("");
    match printer_for(target) {
        Some(p) => p.app(lir, &app.info.name),
        None => Err(vec![
            Diag::error(
                "E-NOTE-ARG",
                app.info.name_span,
                format!("no printer for `@target({target})`: one of {}", target_names()),
            )
            .with_decl(prog.qualified(&app.info)),
        ]),
    }
}
