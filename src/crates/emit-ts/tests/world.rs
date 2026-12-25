//! The programs of `lir/vectors/world`, printed: what an independent model says of each test and of the first trace of
//! each law, by its digest.

#![allow(clippy::panic, clippy::expect_used)]

mod support;

use spec_lang_ir::{EngineOp, LibPath, load_sources_with};
use spec_lang_lir::build::{int, node, prim};
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::program::Given;
use spec_lang_lir::{LTy, Lir, Prim, expand, lower, vectors};
use spec_lang_types::Checked;
use spec_lang_wire::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use support::{bun, lines, project, script};

/// By seed and check: its digest, or `fail E-CODE` where it must stop with that code.
type Wanted = BTreeMap<(String, String), String>;

/// The programs and what is wanted of them: `vectors/world`, or a directory that `vectors/wild.py` wrote.
fn world() -> (PathBuf, PathBuf) {
    if let Some(dir) = std::env::var_os("LIR_WORLD").map(PathBuf::from) {
        return (dir.clone(), dir.join("digests.tsv"));
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors");
    (dir.join("world"), dir.join("digests.tsv"))
}

fn wanted(file: &Path) -> Wanted {
    let text = std::fs::read_to_string(file).expect("the digests");
    let line = |l: &str| match l.split('\t').map(str::to_string).collect::<Vec<_>>().as_slice() {
        [check, digest] => (("0".to_string(), check.clone()), digest.clone()),
        [seed, check, digest] => ((seed.clone(), check.clone()), digest.clone()),
        _ => panic!("{l}"),
    };
    text.lines().map(line).collect()
}

/// Each by the name of its file.
fn programs(dir: &Path) -> Vec<(String, Lir)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).expect("vectors").map(|e| e.expect("a file").path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "json"));
    files.sort();
    assert!(!files.is_empty(), "no program in {}", dir.display());
    let program = |path: PathBuf| {
        let json = Json::parse(&std::fs::read_to_string(&path).expect("a vector")).expect("JSON");
        let name = path.file_stem().and_then(|n| n.to_str()).expect("a name");
        (name.to_string(), vectors::world(&json).unwrap_or_else(|e| panic!("{e}")))
    };
    files.into_iter().map(program).collect()
}

/// The first trace of a law starts where calls have led. Others start in a drawn world.
#[test]
fn every_law_holds_in_many_traces() {
    for (name, lir) in programs(&world().0) {
        let said = lines(&bun(&project(&format!("world-{name}-often"), &lir), &["test/run.ts", "--traces", "50"]));
        for law in &lir.laws {
            let line = said.iter().find(|l| l.contains(&format!("\"{}\"", law.info.qualified)));
            assert!(line.is_some_and(|l| l.contains("\"status\":\"pass\"")), "{}: {line:?}", law.info.qualified);
        }
    }
}

#[test]
fn every_check_ends_as_the_model_says() {
    let (dir, digests) = world();
    ends_as_the_model_says(&dir, &digests);
}

/// The programs that not every printer takes.
#[test]
fn a_call_of_a_task_ends_as_its_run_does() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors/ahead");
    ends_as_the_model_says(&dir, &dir.join("digests.tsv"));
}

fn ends_as_the_model_says(dir: &Path, digests: &Path) {
    let mut wanted = wanted(digests);
    let mut seeds: Vec<String> = wanted.keys().map(|(seed, _)| seed.clone()).collect();
    seeds.dedup();
    let mut wrong = Vec::new();
    for (name, lir) in programs(dir) {
        let project = project(&format!("world-{name}"), &lir);
        for seed in &seeds {
            let out = bun(&project, &["test/run.ts", "--traces", "1", "--seed", seed]);
            let said = lines(&out);
            if said.is_empty() {
                wrong.push(format!("{name}: {}", String::from_utf8_lossy(&out.stderr)));
            }
            for line in said {
                let check = Json::parse(&line).expect("a line of JSON");
                let field = |f: &str| check.get(f).and_then(Json::as_str).unwrap_or("").to_string();
                let Some(want) = wanted.remove(&(seed.clone(), field("check"))) else { panic!("no vector for {line}") };
                // What a test of a file says it gives is of seed 0.
                let is_test = lir.tests.iter().any(|t| t.info.qualified == field("check"));
                if seed != "0" && is_test && field("status") != "pass" {
                    continue;
                }
                // The runner says that a check failed, not with which code.
                let agrees = match want.strip_prefix("fail ") {
                    Some("F-BLOCKED") => field("status") == "blocked",
                    Some(_) => field("status") == "fail",
                    None => field("digest") == want,
                };
                if !agrees {
                    wrong.push(format!("seed {seed}: {want}, not {line}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
    assert!(wanted.is_empty(), "nobody ran {wanted:?}");
}

/// A law whose trace has a task that calls out is asked of planned faults too. `planned.tsv` has such a law, what of its
/// trace leads there, and the digest of its first trace and all the planned ones.
#[test]
fn faults_are_planned_as_the_model_says() {
    let vectors = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors");
    let text = std::fs::read_to_string(vectors.join("planned.tsv")).expect("the digests");
    let mut wanted: BTreeMap<&str, &str> =
        text.lines().map(|l| (l.split('\t').next().unwrap_or(""), l.rsplit('\t').next().unwrap_or(""))).collect();
    let libs = LibPath { dirs: vec![vectors.join("libs")], ..LibPath::default() };
    for name in ["outside", "retry", "tasks"] {
        let text = std::fs::read_to_string(vectors.join(format!("world/{name}.slg"))).expect("a vector");
        let program = load_sources_with(vec![(name.into(), format!("{name}.slg"), text)], &libs);
        let program = program.unwrap_or_else(|f| panic!("{}", f.render()));
        let lir = Checked::typed(program).and_then(|p| lower(&p)).unwrap_or_else(|ds| panic!("{ds:?}"));
        let said = lines(&bun(&project(&format!("world-{name}-planned"), &lir), &["test/run.ts", "--traces", "1"]));
        for line in said {
            let check = Json::parse(&line).expect("a line of JSON");
            let field = |f: &str| check.get(f).and_then(Json::as_str).unwrap_or("").to_string();
            if let Some(digest) = wanted.remove(field("check").as_str()) {
                assert_eq!(field("digest"), digest, "{line}");
            }
        }
    }
    assert!(wanted.is_empty(), "nobody ran {wanted:?}");
}

/// Of a task that keeps its reply, of an event, and of chance.
const OWN: &str = r#"{
  "name": "own", "about": "", "durations": [0], "laws": [], "events": {"said": ["n"]},
  "flow": [{"from": "A", "to": "B", "after": 2000000000}],
  "decls": [
    {"kind": "rule", "name": "say", "params": [["n", [0, 9]]], "body": [["log", "say {n}"], ["emit", "said", ["n"]]]},
    {"kind": "rule", "name": "hear", "params": [["n", [0, 9]], ["k", [0, 9]]], "body": [["log", "hear {n} {k}"]],
     "on": [["event", "said"]]},
    {"kind": "task", "name": "once", "params": [["k", [0, 3]], ["n", [0, 9]]], "key": "k",
     "access": [[["lt", ["seen"], 2], null]], "body": [["do", ["call", "say", ["n"]]], ["return", ["add", "k", "n"]]]},
    {"kind": "rule", "name": "put", "params": [["n", [0, 9]]], "body": [["put", "n", "A"]]},
    {"kind": "rule", "name": "roll", "params": [], "body": [["let", "a", ["int", 1, 6]], ["log", "roll {a}"]]},
    {"kind": "task", "name": "breaks", "params": [], "body": [
      ["all", ["a", "b"], [["call", "roll", []], ["call", "say", [["add", 9, 9]]]]]]}
  ],
  "tests": [
    {"name": "a_kept_reply_is_not_for_everybody", "given": [], "steps": [
      {"do": ["call", "once", [1, 4]], "gives": ["ok", 5], "log": ["say 4", "hear 4 1"]},
      {"do": ["call", "once", [1, 4]], "gives": ["fail", "NotFound"], "log": []}]},
    {"name": "a_seed_that_is_given", "given": [], "steps": [
      {"do": ["call", "roll", []], "gives": ["ok", null], "log": ["roll 1"]}]},
    {"name": "a_deadline_loses_no_race", "given": [], "steps": [
      {"do": ["call", "put", [1]], "gives": ["ok", null], "log": []},
      {"do": ["conflict", 5], "gives": null, "log": []},
      {"do": ["advance", 2000000000], "gives": null, "log": []},
      {"do": ["call", "put", [2]], "gives": ["fail", "Contended"], "log": []}]},
    {"name": "a_stop_in_a_branch", "given": [], "steps": [{"do": ["call", "breaks", []], "gives": ["ok", null], "log": []}]}
  ]
}"#;

/// Tells every call that a trace would record.
const RECORDER: &str = r#"
import type * as rt from "./src/runtime/index.ts";
import { World } from "./src/machine.ts";
import { kernelTable, program } from "./src/program.ts";
import { pretend } from "./test/pretend.ts";
import { TestEngine } from "./test/support/world.ts";

class Recorder extends TestEngine<World> {
  protected override happened(event: rt.Event, reply: rt.Attempt<unknown>): void {
    console.log([event.rule.name, ...event.args, reply.kind].join(" "));
  }
}

const w = program.world(pretend());
const engine = new Recorder(w, kernelTable);
w.engine = engine;
const say = program.rules.find((r) => r.name === "say");
if (say === undefined) throw new Error("no rule");
engine.callOrBegin(say, [4n]);
engine.settle();
const only = { lo: 4n, hi: 5n, inclusive: false } as rt.Range;
console.log(Array.from({ length: 16 }, () => engine.randomInt(only)).join(""));
"#;

fn own() -> Lir {
    let json = Json::parse(OWN).expect("JSON");
    let (mut lir, ticks) = vectors::unexpanded(&json).unwrap_or_else(|e| panic!("{e}"));
    // `hear(n, k = log.size)`: the event has no `k`.
    let log = node(ExprKind::State(spec_lang_ir::StateId(0)), LTy::list(LTy::Text));
    let hear = lir.rules.iter_mut().find(|r| r.info.name == "hear").expect("a rule");
    hear.params[1].default = Some(prim(Prim::ListSize, vec![log], LTy::Int));
    // `@given(random.seed(7))`. From there `vectors/world/chance.slg` rolls a 1.
    let seed = node(ExprKind::Engine { op: EngineOp::RandomSeed, args: vec![int(7, LTy::Int)] }, LTy::Unit);
    lir.tests[1].given.push(Given::Do(seed));
    expand::expand(&mut lir, ticks, false).unwrap_or_else(|d| panic!("{d:?}"));
    lir
}

/// Who may is asked before what is kept, a seed that `@given` sets is not the world's, a deadline is nobody's call, and
/// what stops one branch of an `all` stops the check.
#[test]
fn a_test_says_what_no_vector_does() {
    let said = lines(&bun(&project("world-own", &own()), &["test/run.ts"]));
    let ends: Vec<bool> = said.iter().map(|l| l.contains("\"status\":\"pass\"")).collect();
    assert_eq!(ends, [true, true, true, false], "{said:?}");
}

/// `log` has one line when `hear` is called, and two when it is done. A range that leaves out its end has one number.
#[test]
fn a_recorded_call_has_the_defaults_it_ran_with() {
    let said = script(&project("world-own-recorded", &own()), "recorder.ts", RECORDER);
    assert_eq!(said, ["say 4 Ok", "hear 4 1 Ok", "4444444444444444"]);
}
