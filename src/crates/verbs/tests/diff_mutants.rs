//! Planted mistakes: whatever small change of a program one of its checks notices, `diff` must show too, by an input or
//! a run. The programs are those of the corpus and the two proofs of concept.
//!
//! A run takes about one mutant in so many; which ones depends on the mutant alone, so that a new program changes nothing
//! for the others. `DIFF_EVERY=1` takes all, `DIFF_PART=2/4` the second quarter of those, `DIFF_ONLY=f02` picks programs
//! by a part of their name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use spec_lang_ir::DeclRef;
use spec_lang_mutate::{Mutant, changes};
use spec_lang_testing::{Allowance, Config, Runner, Status, checks};
use spec_lang_types::Checked;
use spec_lang_verbs::diff::diff;
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_world::parallel::{RunResult, first_failure};
use std::path::{Path, PathBuf};

/// Of so many mutants one is tried.
const EVERY: u64 = 97;

/// Mutants that a check notices and `diff` shows nothing of: decl, what is written instead, and why.
const UNSEEN: &[(&str, &str, &str)] = &[
    (
        "hall.bell.ring_out",
        "",
        "it shows only while the pretend `Broken` answers, and `diff` asks with those that answer unasked",
    ),
    ("timers.picky", "true", "its guard refuses at 40s, and the clock of a drawn world stands at 0s"),
];

/// Why `diff` compares nothing of a declaration, whatever its text: then it says so, and promises nothing.
const NOT_COMPARED: [&str; 2] = ["it has type parameters", "its body is `foreign`"];

const STEPS: Allowance = Allowance { together: 20_000_000, each: 1_000_000 };

fn programs() -> Vec<(String, PathBuf)> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
    let mut dirs: Vec<PathBuf> = corpus.filter(|d| d.is_dir()).collect();
    dirs.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)));
    dirs.sort();
    let named = |d: PathBuf| (d.strip_prefix(&repo).unwrap().display().to_string(), d);
    let only = std::env::var("DIFF_ONLY").unwrap_or_default();
    dirs.into_iter().map(named).filter(|(name, _)| name.contains(&only)).collect()
}

/// The names of the checks that pass.
fn green(p: &Checked, config: Config) -> Vec<String> {
    let mut runner = Runner::allowed(p, config, STEPS);
    let all = checks(&p.prog).into_iter().map(|c| runner.check(c).check);
    all.filter(|c| c.status == Status::Pass).map(|c| c.name).collect()
}

/// The first check that passed and does not any more; `None` too when the steps ran out.
fn noticed(p: &Checked, before: &[String], config: Config) -> Option<String> {
    let mut runner = Runner::allowed(p, config, STEPS);
    let mut asked = checks(&p.prog);
    asked.sort_by_key(|c| c.kind());
    let asked = asked.into_iter().filter(|c| before.contains(&c.name(&p.prog)));
    let red = asked.map(|c| runner.check(c).check).find(|c| c.status == Status::Fail)?;
    (!runner.ran_out()).then_some(red.name)
}

/// A number that a mutant has whatever else there is, the same on every machine: FNV-1a of its program, its place there
/// and what it writes.
fn number(program: &str, m: &Mutant) -> u64 {
    let place = format!("{program} {} {} {}", m.span.lo, m.span.hi, m.text);
    place.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn mutated(project: &Project, base: &Loaded<Checked>, m: &Mutant) -> Option<Loaded<Checked>> {
    let file = base.program.prog.sources.get(m.span.file)?;
    let overlay = Overlay::from([(project.path_of(&file.path)?, Some(m.apply(&file.text)?))]);
    project.check(&overlay).ok()
}

#[test]
fn what_a_check_notices_has_a_witness() {
    let every = std::env::var("DIFF_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(EVERY);
    let part = std::env::var("DIFF_PART").unwrap_or_else(|_| "1/1".to_string());
    let (part, parts) = part.split_once('/').expect("DIFF_PART is as 2/4");
    let (part, parts): (u64, u64) = (part.parse().unwrap(), parts.parse().unwrap());
    let is_picked = |n: u64| n.is_multiple_of(every) && n / every % parts + 1 == part;
    let config = Config { runs: 60, traces: 60, steps: 20, jobs: 1, verdict_only: true, ..Config::default() };
    let (mut before, mut tried, mut caught, mut refused, mut unseen) = (0, 0, 0, 0, Vec::new());
    for (name, dir) in programs() {
        let project = Project::open(&dir).unwrap();
        let base = project.check(&Overlay::new()).unwrap_or_else(|s| panic!("{name}: {:?}", s.errors()));
        let p = &base.program.prog;
        let own = p.own().filter(|d| matches!(d, DeclRef::Fn(_) | DeclRef::Rule(_)));
        let all: Vec<Mutant> = own.flat_map(|d| changes(p, d)).collect();
        let picked: Vec<&Mutant> = all.iter().filter(|m| is_picked(number(&name, m))).collect();
        before += all.len();
        if picked.is_empty() {
            continue;
        }
        let passed = green(&base.program, config);
        let said = std::sync::Mutex::new(Vec::new());
        let jobs = std::thread::available_parallelism().map_or(1, usize::from);
        // On as many threads as there are, each mutant by itself.
        first_failure(
            u32::try_from(picked.len()).unwrap(),
            jobs,
            || (),
            |(), i| {
                let m = picked[i as usize];
                let told = mutated(&project, &base, m).and_then(|new| {
                    let check = noticed(&new.program, &passed, config)?;
                    let d = diff(&base, &new, &[], config).unwrap();
                    let shown = d.changed.iter().chain(&d.through).any(|c| !c.witnesses.is_empty());
                    let whys = d.changed.iter().filter_map(|c| c.why.as_ref());
                    let says_so = whys.into_iter().any(|why| NOT_COMPARED.iter().any(|x| why.starts_with(x)));
                    Some((check, shown, says_so))
                });
                said.lock().unwrap().push((i, told));
                RunResult::<()> { tally: 0, failure: None, record: None }
            },
        );
        let mut said = said.into_inner().unwrap();
        said.sort_by_key(|(i, _)| *i);
        tried += said.len();
        for (i, told) in said {
            let Some((check, shown, says_so)) = told else { continue };
            caught += 1;
            if says_so && !shown {
                refused += 1;
            } else if !shown {
                let m = picked[i as usize];
                unseen.push((p.qualified(p.info(m.decl)), m.was(p).to_string(), m.text.clone(), check, name.clone()));
            }
        }
        println!(
            "{name}: {} mutants tried so far, {caught} noticed, {} of them without a witness",
            tried,
            unseen.len()
        );
    }
    for (decl, was, is, check, name) in &unseen {
        println!("{name}  {decl}: `{was}` as `{is}` is noticed by {check} and has no witness");
    }
    println!("{before} mutants, one in {every}, part {part} of {parts}: {tried} tried, {caught} noticed");
    println!("{} without a witness, {refused} more that `diff` says it does not compare", unseen.len());
    let excused = |u: &&(String, String, String, String, String)| UNSEEN.iter().any(|x| (x.0, x.1) == (&u.0, &u.2));
    let new: Vec<_> = unseen.iter().filter(|u| !excused(u)).collect();
    assert!(new.is_empty(), "{new:#?}");
}
