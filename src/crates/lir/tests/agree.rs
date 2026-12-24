//! The LIR evaluator reports what the engine reports, check by check, with the
//! same seed and counts: on the programs of `src/corpus`, green but for what
//! their `expected.tsv` lists, and on the refused ones of `src/golden`.
//! `src/bin/corpus` judges the POCs and the printed languages too.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/refused.rs"]
mod refused;

use spec_lang_diag::Diag;
use spec_lang_lir::eval;
use spec_lang_testing::{CheckResult, Config, Kind, Report, Status, run_all};
use spec_lang_types::Checked;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Every check of a run as `(name, status, code)`; no code for one that is green, or not run by one of the two.
type Statuses = Vec<(String, &'static str, &'static str)>;

fn code(d: Option<&Diag>) -> &'static str {
    d.map(|d| d.code).filter(|code| *code != "E-UNSUPPORTED").unwrap_or_default()
}

/// The name the LIR gives each check of the engine's report, in its order.
fn names(report: &Report) -> Vec<String> {
    let mut out = Vec::new();
    let mut row = 0;
    let mut last = "";
    for c in &report.checks {
        if c.kind == Kind::Case {
            row = if c.decl == last { row + 1 } else { 0 };
            last = &c.decl;
            out.push(format!("{} case[{row}]", c.decl));
        } else {
            last = "";
            out.push(c.decl.clone());
        }
    }
    out
}

fn word(status: Status) -> &'static str {
    match status {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::Blocked => "blocked",
    }
}

/// What the tests that are red by an `assert` say of it, by their names. Of a property the engine shows a smaller case.
fn asserts(report: &Report) -> BTreeMap<String, String> {
    let red = report.checks.iter().filter(|c| c.kind == Kind::Test);
    red.filter_map(|c| Some((c.decl.clone(), saw(c.diag.as_ref()?)?))).collect()
}

fn saw(d: &Diag) -> Option<String> {
    let lines: Vec<String> = d.saw.iter().map(|s| s.line()).collect();
    let says = format!("{}, expected {:?}, found {:?}: {}", d.message, d.expected, d.found, lines.join("; "));
    (d.code == "F-TEST" && d.message.starts_with("assert ")).then_some(says)
}

fn statuses(report: &Report) -> Statuses {
    let says = |c: &CheckResult| if c.vacuous { "vacuous" } else { word(c.status) };
    names(report).into_iter().zip(&report.checks).map(|(name, c)| (name, says(c), code(c.diag.as_ref()))).collect()
}

/// The checks that are not green, as `expected.tsv` lists them (`scripts/corpus/README.md`): `<check>`, `fail` or
/// `blocked`, and the code, with a tab between. One that a `foreign` body blocks is as green as the engine can make it.
fn not_green(report: &Report) -> BTreeSet<String> {
    names(report)
        .into_iter()
        .zip(&report.checks)
        .filter(|(_, c)| c.status != Status::Pass && !c.blocked_by_foreign())
        .map(|(name, c)| format!("{name}\t{}\t{}", word(c.status), c.diag.as_ref().map_or("", |d| d.code)))
        .collect()
}

/// The lines of the program's `expected.tsv`; a program without one is green.
fn expected(program: &Path) -> BTreeSet<String> {
    let file = program.join("expected.tsv");
    let text = if file.exists() { std::fs::read_to_string(file).unwrap() } else { String::new() };
    text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(str::to_string).collect()
}

/// The LIR says what the engine does, or refuses the program where that says it must, with that code and no other.
fn agrees(dir: &Path, program: &Checked, engine: &Report) {
    let lir = lir(program, Config::default());
    match refused::by_the_lir(dir) {
        None => {
            let (statuses_of_lir, mut said) = lir.unwrap_or_else(|e| panic!("{}: {e:?}", dir.display()));
            assert_eq!(statuses_of_lir, statuses(engine), "{}", dir.display());
            let should = asserts(engine);
            said.retain(|name, _| should.contains_key(name));
            assert_eq!(said, should, "{}", dir.display());
        }
        Some(code) => {
            let refusals = lir.expect_err(&format!("{}: the LIR takes it; delete its `refused`", dir.display()));
            assert!(refusals.iter().all(|d| d.code == code), "{}: {refusals:?}", dir.display());
        }
    }
}

/// The LIR's checks of the same run with what its red asserts say, or why it does not take the program.
fn lir(program: &Checked, cfg: Config) -> Result<(Statuses, BTreeMap<String, String>), Vec<Diag>> {
    let Config { seed, runs, traces, steps, prefix, reached_only, verdict_only, jobs, digests } = cfg;
    let checks = eval::run_all(
        &spec_lang_lir::lower(program)?,
        eval::Config { seed, runs, traces, steps, prefix, reached_only, verdict_only, jobs, digests },
    );
    for c in &checks {
        let wrong = c.diag.as_ref().filter(|d| d.message.contains("trusted"));
        assert!(wrong.is_none(), "{}: no printed program would see this: {wrong:?}", c.name);
    }
    let said = checks.iter().filter_map(|c| Some((c.name.clone(), saw(c.diag.as_ref()?)?))).collect();
    let says = |c: &eval::CheckOutcome| if c.vacuous { "vacuous" } else { c.status.as_str() };
    Ok((checks.into_iter().map(|c| (c.name.clone(), says(&c), code(c.diag.as_ref()))).collect(), said))
}

fn directories(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let mut out: Vec<PathBuf> = entries.filter(|e| e.is_dir()).collect();
    out.sort();
    out
}

fn source(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

#[test]
fn every_corpus_program_agrees_with_the_engine() {
    let programs = directories(&source("corpus"));
    assert!(programs.len() >= 39, "found only {} programs", programs.len());
    for dir in programs {
        let prog = spec_lang_ir::load_project(&dir).unwrap_or_else(|f| panic!("{}", f.render()));
        let program = spec_lang_check::check(prog).unwrap();
        let engine = run_all(&program, Config::default());
        assert_eq!(not_green(&engine), expected(&dir), "{}\n{}", dir.display(), engine.human(&program.prog.sources));
        agrees(&dir, &program, &engine);
    }
}

#[test]
fn every_golden_program_that_runs_agrees_with_the_engine() {
    let mut failed = 0;
    for dir in directories(&source("golden")).iter().flat_map(|code| directories(code)) {
        // The rest is refused before a check runs, which `cli/tests/golden.rs` pins.
        let Ok(prog) = spec_lang_ir::load_project(&dir) else { continue };
        let Ok(program) = spec_lang_check::check(prog) else { continue };
        let engine = run_all(&program, Config::default());
        failed += engine.count(Status::Fail);
        // One that is red on the engine may be refused by the LIR without a word about it.
        if engine.green() || lir(&program, Config::default()).is_ok() {
            agrees(&dir, &program, &engine);
        }
    }
    assert!(failed > 10, "only {failed} failing checks: is src/golden there?");
}
