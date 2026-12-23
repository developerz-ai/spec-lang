//! What is printed for the programs of `lir/vectors/world`, built and run: each step of each test, and by its digest the
//! whole of each test and the first trace of each law, is what the model says. `LIR_WORLD=<dir>` names a folder that
//! `lir/vectors/wild.py` wrote instead.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_emit_cpp::PRINTER;
use spec_lang_lir::build::{int, local, node, prim};
use spec_lang_lir::eval::{Config, run_all};
use spec_lang_lir::node::{ExprKind, StmtKind};
use spec_lang_lir::{Body, LTy, Lir, Prim, Printer, TestsMode, vectors};
use spec_lang_wire::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use support::{Batch, field, said};

/// The programs, by name.
fn programs(dir: &Path) -> Vec<(String, Lir)> {
    let entries = std::fs::read_dir(dir).expect("the vectors");
    let mut paths: Vec<PathBuf> = entries.map(|e| e.expect("a file").path()).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
    paths.sort();
    let read = |path: &PathBuf| {
        let text = std::fs::read_to_string(path).expect("a text");
        let json = Json::parse(&text).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        let lir = vectors::world(&json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        (path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string(), lir)
    };
    paths.iter().map(read).collect()
}

/// How each check ends, by seed and name: `[<seed> TAB] <check> TAB <digest>` a line.
fn wanted(file: &Path) -> BTreeMap<(u64, String), String> {
    let text = std::fs::read_to_string(file).expect("the digests");
    let row = |line: &str| match line.split('\t').collect::<Vec<_>>()[..] {
        [name, end] => ((0, name.to_string()), end.to_string()),
        [seed, name, end] => ((seed.parse().expect("a seed"), name.to_string()), end.to_string()),
        _ => panic!("no digest: {line}"),
    };
    text.lines().map(row).collect()
}

#[test]
fn every_check_ends_as_the_model_says() {
    let vectors = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors");
    let wild = std::env::var_os("LIR_WORLD").map(PathBuf::from);
    let (world, file) = match &wild {
        Some(dir) => (dir.clone(), dir.join("digests.tsv")),
        None => (vectors.join("world"), vectors.join("digests.tsv")),
    };
    let (programs, wanted) = (programs(&world), wanted(&file));
    let batch: Vec<(String, &Lir)> = programs.iter().map(|(name, lir)| (name.clone(), lir)).collect();
    let batch = Batch::built(if wild.is_some() { "wild" } else { "world" }, &batch);

    let seeds: BTreeSet<u64> = wanted.keys().map(|(seed, _)| *seed).collect();
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for (name, _) in &programs {
        for seed in &seeds {
            let (code, lines, complaint) = batch.run(name, &["--traces", "1", "--seed", &seed.to_string()]);
            assert_eq!(code, Some(0), "{name} of seed {seed}: {complaint}");
            for line in lines.lines() {
                // The digest, or how it failed and what it says.
                let end = match said(line, "digest") {
                    Some(digest) => digest.to_string(),
                    None => format!("fail {}", said(line, "code").unwrap_or_default()),
                };
                // What a test of a file says it gives is of seed 0.
                if *seed > 0 && ["fail F-TEST", "fail F-BLOCKED"].contains(&end.as_str()) {
                    continue;
                }
                checked += 1;
                let check = field(line, "check");
                let want = wanted.get(&(*seed, check.to_string())).map_or("nothing", String::as_str);
                if want != end {
                    let why = said(line, "diagnostic").unwrap_or_default();
                    wrong.push(format!("{check} of seed {seed}: {want}, not {end} {why}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {checked}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(seeds.len() > 1 || checked == wanted.len(), "{checked} of {}", wanted.len());
}

/// `blocks`, where the first step of `long(n)` is `one(if n == 1 then fail Odd else n)`: an argument is a part of the
/// step, so its failure comes when the step is made, once, and not in every pass.
fn with_an_argument_that_fails(programs: Vec<(String, Lir)>) -> Lir {
    let mut lir = programs.into_iter().find(|(name, _)| name == "blocks").expect("the program").1;
    let long = lir.rules.iter_mut().find(|r| r.info.qualified == "blocks.long").expect("the task");
    let Body::Expr(body) = &mut long.body else { panic!("a body") };
    let ExprKind::Block(body) = &mut body.kind else { panic!("a block") };
    let StmtKind::Expr(first) = &mut body.stmts[0].kind else { panic!("a statement") };
    let ExprKind::Step { call, .. } = &mut first.kind else { panic!("a step") };
    let ExprKind::CallRule { args, .. } = &mut call.kind else { panic!("a call of a rule") };
    let n = || local("n", LTy::Int);
    let odd = ExprKind::Fail { name: "Odd".into(), ty: None, args: Vec::new() };
    let either = ExprKind::If {
        cond: Box::new(prim(Prim::Eq, vec![n(), int(1, LTy::Int)], LTy::Bool)),
        then: Box::new(node(odd, LTy::Int)),
        els: Box::new(n()),
    };
    args[0] = Some(node(either, LTy::Int));
    lir
}

/// Past the first trace of a law, and where no program of the vectors goes, the evaluator is the judge.
#[test]
fn an_argument_that_fails_is_what_its_step_gave() {
    let lir =
        with_an_argument_that_fails(programs(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors/world")));
    let batch = Batch::built("world-odd", &[("odd".to_string(), &lir)]);
    for seed in 0..4 {
        let outcomes = run_all(&lir, Config { seed, traces: 50, digests: true, ..Config::default() });
        let wanted: Vec<_> =
            outcomes.iter().map(|c| (c.name.as_str(), c.digest.as_ref().map(|d| d.to_string()))).collect();
        let (_, lines, _) = batch.run("odd", &["--traces", "50", "--seed", &seed.to_string()]);
        let got = lines.lines().map(|l| (field(l, "check"), said(l, "digest").map(str::to_string)));
        assert_eq!(got.collect::<Vec<_>>(), wanted, "seed {seed}");
        assert!(wanted.iter().any(|(_, digest)| digest.is_some()), "seed {seed}");
    }
}

#[test]
fn an_app_in_which_something_waits_is_refused() {
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors/world");
    let (_, lir) = programs(&world).into_iter().next().expect("a program");
    let said = PRINTER.app(&lir, "none").err().unwrap_or_default();
    assert_eq!(said.iter().map(|d| d.code).collect::<Vec<_>>(), ["E-UNSUPPORTED"]);
    assert!(said.iter().all(|d| d.message.contains("something waits")), "{said:?}");
}

#[test]
fn a_program_pays_for_what_waits_in_it() {
    let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors/world");
    let programs = programs(&world);
    let carried = |name: &str| {
        let (_, lir) = programs.iter().find(|(n, _)| n == name).expect("the program");
        let files = PRINTER.tests(lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{ds:?}"));
        let parts = ["src/rt/world.cpp", "src/rt/task.cpp", "src/rt/chance.cpp", "tests/rt/choice.cpp"];
        parts.map(|part| files.iter().any(|f| f.path == part))
    };
    assert_eq!(carried("still"), [false, false, false, false]);
    assert_eq!(carried("clock"), [true, false, false, true]);
    assert!(carried("tasks")[1]);
    assert!(carried("chance")[2]);
}
