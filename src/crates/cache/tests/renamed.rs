//! What is only called something else is the same, so nothing runs again, but where a run could see the name.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use spec_lang_cache::{Cache, Store, Tested, run};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::{DeclRef, LibPath, NameTarget, Program, load_sources_with, load_texts, read_project};
use spec_lang_testing::{Config, Status, checks};
use spec_lang_types::Checked;
use std::path::{Path, PathBuf};

const FEW: Config = Config {
    seed: 0,
    runs: 4,
    traces: 3,
    steps: 6,
    prefix: 2,
    reached_only: false,
    verdict_only: false,
    jobs: 2,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: false,
};

fn store(name: &str) -> Store {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("renamed-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    Store::On(Cache::at(&dir))
}

fn checked(p: Program) -> Checked {
    spec_lang_check::check(p).unwrap_or_else(|e| panic!("{:?}", e.errors))
}

/// The program with a new name for each of its own declarations that `is` true of, and the moves that say so. It has
/// been checked: which member `x.f()` calls, only a type tells.
fn renamed(p: &Program, libs: &LibPath, is: fn(DeclRef) -> bool) -> (Checked, Moves) {
    // A part of a use of a kind is called as its kind says, behind the name of the use.
    // The text of a library is not the program's to change.
    let is_ours = |d: DeclRef| p.own().any(|own| own == d) && p.module(p.info(d).module).library.is_none();
    // The name of a use is in that of each part: `Level` in the state `Level.kept_before`, which a run sees.
    let is_whole = |d: DeclRef| p.expansion(d).is_none_or(|x| x.parts.iter().all(|(_, part)| is(*part)));
    let is = |d: DeclRef| is(d) && !p.is_part(d) && is_whole(d) && is_ours(d);
    let own = p.modules.iter().skip(1).filter(|m| m.library.is_none());
    let sources = own.map(|m| {
        let file = m.ast.as_ref().unwrap().span.file;
        let mut text = p.sources.get(file).unwrap().text.clone();
        for n in p.names.iter().rev().filter(|n| n.span.file == file) {
            if matches!(n.to, NameTarget::Decl(d) if is(d)) {
                text.insert_str(n.span.hi as usize, "_new");
            }
        }
        (m.name.clone(), m.path.clone(), text)
    });
    let new = load_sources_with(sources.collect(), libs).unwrap_or_else(|e| panic!("{}", e.render()));
    let mut moves = Moves::default();
    for name in p.own().filter(|d| is(*d)).map(|d| p.qualified(p.info(d))) {
        moves.moved(&name, &format!("{name}_new"));
    }
    (checked(new), moves)
}

fn ran(p: &Checked, moves: &Moves, config: Config, store: &Store) -> Tested {
    run(p, &Index::of(&p.prog, moves), &checks(&p.prog), config, store)
}

/// The programs whose checks take long have nothing here that the others lack.
fn programs() -> Vec<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let slow = ["evaluation-order", "limits-no-end", "order-of-ends"];
    let corpus = std::fs::read_dir(src.join("corpus")).unwrap().map(|e| e.unwrap().path());
    let corpus = corpus.filter(|dir| dir.is_dir() && !slow.iter().any(|name| dir.ends_with(name)));
    let all: Vec<PathBuf> = corpus.chain([src.join("../pocs/todo-app/src")]).collect();
    assert!(all.len() > 200, "found only {} programs", all.len());
    all
}

fn load(dir: &Path) -> (Program, LibPath) {
    let libs = LibPath::for_project(dir);
    (load_texts(dir, &read_project(dir).unwrap(), &libs).unwrap_or_else(|e| panic!("{}", e.render())), libs)
}

fn is_seen_by_nobody(d: DeclRef) -> bool {
    matches!(d, DeclRef::Fn(_) | DeclRef::Const(_))
}

/// Every `fn`, constant and rule of a program at once.
#[test]
fn a_new_name_runs_nothing_again() {
    let (mut kept, mut again) = (0, Vec::new());
    for dir in programs() {
        let name = dir.components().next_back().unwrap().as_os_str().display().to_string();
        let (p, libs) = load(&dir);
        let p = checked(p);
        let (new, moves) = renamed(&p.prog, &libs, |d| matches!(d, DeclRef::Rule(_)) || is_seen_by_nobody(d));
        let store = store(&name);
        ran(&p, &Moves::default(), FEW, &store);
        let known = ran(&new, &moves, FEW, &store);
        let fresh = ran(&new, &moves, FEW, &Store::Off);
        for (known, fresh) in known.report.checks.iter().zip(&fresh.report.checks) {
            assert_eq!(
                (&known.name, known.status, &known.evidence, &known.unmet, known.vacuous, &known.pending),
                (&fresh.name, fresh.status, &fresh.evidence, &fresh.unmet, fresh.vacuous, &fresh.pending),
                "{name}"
            );
        }
        kept += known.cost.cached;
        if known.cost.ran > 0 {
            again.push(format!("{name} {}", known.cost.ran));
        }
    }
    eprintln!("{kept} kept, again {again:?}");
    // Those that are red, that have no initial world, or that print a step.
    assert!(kept > 1000 && !again.iter().any(|name| name.starts_with("src ")), "{kept} kept, again {again:?}");
}

/// What a run saw is the same to the last value, whatever a `fn` or a constant is called.
#[test]
fn no_run_sees_what_a_function_is_called() {
    let digests = Config { digests: true, ..FEW };
    for dir in programs() {
        let (p, libs) = load(&dir);
        let p = checked(p);
        let (new, moves) = renamed(&p.prog, &libs, is_seen_by_nobody);
        let saw = |t: Tested| t.report.checks.into_iter().map(|c| c.digest).collect::<Vec<_>>();
        let (before, after) =
            (ran(&p, &Moves::default(), digests, &Store::Off), ran(&new, &moves, digests, &Store::Off));
        assert_eq!(saw(before), saw(after), "{}", dir.display());
    }
}

/// A law can print a step or a world, and the name is in it.
#[test]
fn a_name_that_a_law_prints_counts() {
    let libs = LibPath::default();
    let is_rule = |d: DeclRef| matches!(d, DeclRef::Rule(_));
    let is_state = |d: DeclRef| matches!(d, DeclRef::State(_));
    let law = |name: &str, is: fn(DeclRef) -> bool, body: &str| {
        let tank = "state level: Int = 0;
@uses(level.write) pub rule up() = { level = level + 1; }
@uses(level.write) pub rule down() = { level = level - 1; }
";
        let laws = format!(
            "use tank;
type Move = tank.up | tank.down;
fn text(x: Move) -> Text = \"{{x}}\";
law says(t: Trace[Move]) = {body};
"
        );
        let module = |name: &str, text: &str| (name.to_string(), format!("{name}.slg"), text.to_string());
        let p = load_sources_with(vec![module("laws", &laws), module("tank", tank)], &libs);
        let p = p.unwrap_or_else(|e| panic!("{}", e.render()));
        let p = checked(p);
        let (new, moves) = renamed(&p.prog, &libs, is);
        let store = store(name);
        assert_eq!(ran(&p, &Moves::default(), FEW, &store).report.checks[0].status, Status::Pass, "{name}");
        let after = ran(&new, &moves, FEW, &store);
        (after.report.checks[0].status, after.cost.ran)
    };
    assert_eq!(law("step", is_rule, "t.steps.all(s => not \"{s.event}\".contains(\"new\"))"), (Status::Fail, 1));
    assert_eq!(law("world", is_state, "t.states.all(w => \"{w}\".contains(\"tank.level:\"))"), (Status::Fail, 1));
    assert_eq!(law("handed", is_rule, "t.steps.all(s => not text(s.event).contains(\"new\"))"), (Status::Fail, 1));
    assert_eq!(law("silent", is_rule, "t.states.all(w => w.level > -99)"), (Status::Pass, 0));
}

/// A test says which tasks it leaves waiting, by their names.
#[test]
fn the_name_of_a_task_that_waits_counts() {
    let text = "state n: Int = 0;
rule no() = { fail Busy; }
@assume(\"it only fails\") @retry(3, backoff: 5s) task work() = { no(); }
test leaves_it = { work.start(); assert n == 0; }
test asks = { work.start(); assert tasks.dead == []; }
";
    let libs = LibPath::default();
    let p = load_sources_with(vec![("m".into(), "m.slg".into(), text.into())], &libs);
    let p = p.unwrap_or_else(|e| panic!("{}", e.render()));
    let (new, moves) = renamed(&p, &libs, |d| matches!(d, DeclRef::Rule(_)));
    let store = store("waits");
    let left = |t: &Tested| t.report.checks.iter().map(|c| c.pending.clone()).collect::<Vec<_>>();
    let before = left(&ran(&checked(p), &Moves::default(), FEW, &store));
    assert_eq!((before[0][0].task.as_str(), before[1].len()), ("m.work", 0));
    let (after, fresh) = (ran(&new, &moves, FEW, &store), ran(&new, &moves, FEW, &Store::Off));
    assert_eq!((left(&after)[0][0].task.as_str(), left(&after)), ("m.work_new", left(&fresh)));
    // Nothing has changed since, so all of it is kept, what waits too.
    let again = ran(&new, &moves, FEW, &store);
    assert_eq!((again.cost.ran, left(&again)), (0, left(&fresh)));
}

/// `w.level` is looked up in the world by its name. When two states change their names, a law that says the same as
/// before asks for the other one.
#[test]
fn a_law_asks_for_a_state_by_its_name() {
    let store = store("swapped");
    let ran = |[up, down]: [&str; 2], moves: &Moves| {
        let text = format!(
            "state {up}: Int = 0;
state {down}: Int = 0;
rule step() = {{ {up} = {up} + 1; {down} = {down} - 1; }}
law grows(t: Trace[step]) = t.states.all(w => w.level >= t.states[0].level);
"
        );
        let p = load_sources_with(vec![("m".into(), "m.slg".into(), text)], &LibPath::default());
        let tested = ran(&checked(p.unwrap_or_else(|e| panic!("{}", e.render()))), moves, FEW, &store);
        (tested.report.checks[0].status, tested.cost.ran)
    };
    assert_eq!(ran(["level", "depth"], &Moves::default()), (Status::Pass, 1));
    let mut moves = Moves::default();
    for (from, to) in [("m.level", "m.other"), ("m.depth", "m.level"), ("m.other", "m.depth")] {
        moves.moved(from, to);
    }
    assert_eq!(ran(["depth", "level"], &moves), (Status::Fail, 1));
}
