//! Planted mistakes that turn a law red: the test which the report prints to keep is pasted below the law, and there it is
//! taken without a word and red. The programs are those of the corpus, two proofs of concept.
//!
//! A run takes about one mutant in so many; which ones depends on the mutant alone. `PASTED_EVERY=1` takes all,
//! `PASTED_PART=2/4` the second quarter of those, `PASTED_ONLY=f02` picks programs by a part of their name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use spec_lang_check::lint;
use spec_lang_ir::DeclRef;
use spec_lang_mutate::{Mutant, changes};
use spec_lang_testing::{Allowance, Check, Config, Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_wire::shown;
use spec_lang_world::parallel::{RunResult, first_failure};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Of so many mutants one is tried.
const EVERY: u64 = 41;

const STEPS: Allowance = Allowance { together: 20_000_000, each: 1_000_000 };

fn programs() -> Vec<(String, PathBuf)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
    let mut dirs: Vec<PathBuf> = corpus.filter(|d| d.is_dir()).collect();
    dirs.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)));
    dirs.sort();
    assert!(dirs.len() > 200, "found only {} programs", dirs.len());
    let named = |d: PathBuf| (shown(d.strip_prefix(&repo).unwrap()), d);
    let only = std::env::var("PASTED_ONLY").unwrap_or_default();
    dirs.into_iter().map(named).filter(|(name, _)| name.contains(&only)).collect()
}

/// A number that a mutant has whatever else there is, the same on every machine: FNV-1a of its program, its place there
/// and what it writes.
fn number(program: &str, m: &Mutant) -> u64 {
    let place = format!("{program} {} {} {}", m.span.lo, m.span.hi, m.text);
    place.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// What the check of a program warns of.
fn warned(p: &Checked) -> Vec<String> {
    lint(&p.prog, &p.typed).iter().map(|d| format!("{} {}", d.code, d.message)).collect()
}

/// What a red law brings to paste.
enum Brings {
    Test,
    /// A test that is none, and why.
    Wrong(String),
    /// No test; `yet`: one could ask it.
    None {
        yet: bool,
    },
}

/// What each red law of the program with this mistake brings.
fn red(project: &Project, base: &Loaded<Checked>, m: &Mutant, config: Config) -> Vec<Brings> {
    let with_it = || {
        let file = base.program.prog.sources.get(m.span.file)?;
        let mistaken = Overlay::from([(project.path_of(&file.path)?, Some(m.apply(&file.text)?))]);
        Some((project.check(&mistaken).ok()?, mistaken))
    };
    let Some((loaded, mistaken)) = with_it() else { return Vec::new() };
    let p = &loaded.program.prog;
    let laws = checks(p).into_iter().filter(|c| matches!(c, Check::Law(_)));
    let mut out = Vec::new();
    for law in laws {
        let judged = Runner::allowed(&loaded.program, config, STEPS).check(law).check;
        let Some(c) = judged.diag.filter(|d| d.code == "F-LAW").and_then(|d| d.counterexample) else { continue };
        let Some(test) = c.test else {
            out.push(Brings::None { yet: c.yet });
            continue;
        };
        let home = p.info(law.decl()).module;
        let source = p.module(home).ast.as_ref().and_then(|ast| p.sources.get(ast.span.file)).unwrap();
        let mut with = mistaken.clone();
        with.insert(project.path_of(&source.path).unwrap(), Some(format!("{}\n{test}\n", source.text)));
        let ended = pasted(project, &with, &loaded.program, home.0, config);
        out.push(ended.map_or_else(|why| Brings::Wrong(format!("{why}\n{test}")), |()| Brings::Test));
    }
    out
}

/// How the one test ends that the program with these texts has and `before` has not.
fn pasted(project: &Project, with: &Overlay, before: &Checked, home: u32, config: Config) -> Result<(), String> {
    let there = project.check(with).map_err(|stopped| format!("refused: {:?}", stopped.errors()))?;
    let q = &there.program.prog;
    let (was, is) = (warned(before), warned(&there.program));
    if was != is {
        return Err(format!("warned of: {:?}", is.iter().filter(|w| !was.contains(w)).collect::<Vec<_>>()));
    }
    let is_new = |c: &Check| match c.decl() {
        DeclRef::Test(t) => {
            let info = &q.test(t).info;
            info.module.0 == home
                && before.prog.tests.iter().all(|x| (x.info.module, &x.info.name) != (info.module, &info.name))
        }
        _ => false,
    };
    let test = checks(q).into_iter().find(is_new).ok_or("no such test")?;
    let ended = Runner::allowed(&there.program, config, STEPS).check(test).check;
    match (ended.status, ended.diag) {
        (Status::Fail, Some(d)) if d.code == "F-TEST" => Ok(()),
        (status, d) => Err(format!("{status:?}: {:?}", d.map(|d| format!("{} {}", d.code, d.message)))),
    }
}

#[test]
fn what_a_red_law_prints_to_keep_is_taken_and_red() {
    let every = std::env::var("PASTED_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(EVERY);
    let part = std::env::var("PASTED_PART").unwrap_or_else(|_| "1/1".to_string());
    let (part, parts) = part.split_once('/').expect("PASTED_PART is as 2/4");
    let (part, parts): (u64, u64) = (part.parse().unwrap(), parts.parse().unwrap());
    let is_picked = |n: u64| n.is_multiple_of(every) && n / every % parts + 1 == part;
    let config = Config { jobs: 1, runs: 20, traces: 20, steps: 20, digests: false, ..Config::default() };
    let programs = programs();
    let [reds, none, yet] = [const { AtomicUsize::new(0) }; 3];
    let wrong = Mutex::new(Vec::new());
    let jobs = std::thread::available_parallelism().map_or(4, usize::from).min(8);
    first_failure(
        u32::try_from(programs.len()).unwrap(),
        jobs,
        || (),
        |(), i| {
            let (name, dir) = &programs[i as usize];
            let project = Project::open(dir).unwrap();
            let base = project.check(&Overlay::new()).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
            let p = &base.program.prog;
            let own = p.own().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)));
            let all = own.flat_map(|d| changes(p, d)).filter(|m| is_picked(number(name, m)));
            for (m, law) in
                all.flat_map(|m| red(&project, &base, &m, config).into_iter().map(move |law| (m.clone(), law)))
            {
                reds.fetch_add(1, Ordering::Relaxed);
                match law {
                    Brings::Test => {}
                    Brings::None { yet: could } => {
                        none.fetch_add(1, Ordering::Relaxed);
                        yet.fetch_add(usize::from(could), Ordering::Relaxed);
                    }
                    Brings::Wrong(why) => {
                        wrong.lock().unwrap().push(format!("{name}: `{}` as `{}`: {why}", m.was(p), m.text));
                    }
                }
            }
            RunResult::<()> { tally: 0, failure: None, record: None }
        },
    );
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort_unstable();
    let [reds, none, yet] = [reds, none, yet].map(AtomicUsize::into_inner);
    let not_yet = format!("{none} of them without a test, which {yet} could have");
    println!("{reds} red laws, {not_yet}, {} with one that is none", wrong.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    assert!(reds > none, "no test was looked at");
}
