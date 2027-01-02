//! The cache never changes an answer. A program runs with the results of every program before it, and once more on
//! its own: both must say the same of every check. One of the runs that keep results asks for digests, so there
//! a check must also have seen the same, which shows a stale result long before it shows in a verdict.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/edits.rs"]
mod edits;
#[path = "../../cli/tests/support/pool.rs"]
mod pool;

use edits::Texts;
use spec_lang_cache::{Cache, Store, Tested, run, values};
use spec_lang_check::{CheckFailure, check_forms, check_values};
use spec_lang_ident::{Index, Moves};
use spec_lang_ir::{LibPath, load_texts, read_project};
use spec_lang_testing::{CheckResult, Config, Evidence, Status, checks};
use spec_lang_types::{Checked, infer_and_settle};
use spec_lang_world::{Digest, Rng, seed_for};
use std::path::{Path, PathBuf};

/// Few runs of each check, and what they saw. That a check reads something shows in its first runs or never.
const CONFIG: Config = Config {
    seed: 0,
    runs: 6,
    traces: 4,
    steps: 6,
    prefix: 4,
    reached_only: false,
    verdict_only: false,
    jobs: 1,
    closures_after: Some(12),
    kept: 256 << 20,
    digests: true,
};

/// Edited programs per program that are compared: as many as `EDITS` says, or this many.
const EDITS: usize = 60;

/// The edits that are drawn: those of `WALK`, or these.
const WALK: u64 = 7;

/// A number from the environment.
fn given(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    Some(text.parse().unwrap_or_else(|_| panic!("{name} is a number, not {text:?}")))
}

/// Programs whose checks take a hundred times as long as those of the others get a tenth of the edits: long traces, and
/// loops and recursions that an edit leaves without an end.
const SLOW: [&str; 4] =
    ["pocs/platformer/src", "src/corpus/evaluation-order", "src/corpus/f36-test-rows", "src/corpus/order-of-ends"];

/// The program whose checks spend their whole budget before any edit, and after nearly every one that types: a
/// thirtieth of the edits.
const ENDLESS: &str = "src/corpus/limits-no-end";

/// An empty cache of its own.
fn cache(name: &str) -> Store {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cache-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    Store::On(Cache::at(&dir))
}

/// `None` for texts that are no program. What is wrong with its values is the same whether or not `store` is asked.
fn checked(dir: &Path, libs: &LibPath, texts: &Texts, store: &Store) -> Option<Checked> {
    let forms = || {
        let mut p = load_texts(dir, texts, libs).ok()?;
        let types = infer_and_settle(&mut p);
        check_forms(p, types).ok()
    };
    let p = forms()?;
    let index = Index::of(&p.prog, &Moves::default());
    let (kept, fresh) = (values(p, &index, store), check_values(forms()?));
    let wrong = |r: &Result<Checked, Box<CheckFailure>>| r.as_ref().err().map(|f| format!("{:?}", f.errors));
    assert_eq!(wrong(&kept), wrong(&fresh), "{texts:?}");
    kept.ok()
}

/// What a report says of each check, but the time it took. A run without digests is one half of what the other says.
fn said(tested: &Tested, digests: bool) -> Vec<String> {
    let digest = |d: Option<Digest>| d.filter(|_| digests).map_or(String::new(), |d| d.to_string());
    let checks = tested.report.checks.iter();
    checks.map(|c| format!("{} {} {:?} {} {}", c.name, c.label, c.status, seen(c), digest(c.digest))).collect()
}

/// What was tried, the steps it took, what was waited for in vain and the tasks left waiting. How often a check that failed was run hangs on where its counterexample
/// is from.
fn seen(c: &CheckResult) -> String {
    let calls = if let Evidence::Traces(traces) = &c.evidence { &traces.calls[..] } else { &[] };
    if c.status == Status::Fail {
        return String::new();
    }
    format!("{} {calls:?} {:?} {} {:?} {:?}", c.evidence, c.unmet, c.vacuous, c.pending, c.took)
}

/// Whether a check is broken by a case of an earlier run, which a fresh one need not draw.
fn by_an_earlier_run(c: &CheckResult) -> bool {
    let notes = c.diag.iter().flat_map(|d| &d.notes);
    c.status == Status::Fail && notes.into_iter().any(|n| n.starts_with("kept from an earlier run: "))
}

/// The repository.
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Every program of the corpus and of the proofs of concept, by its path in the repository.
fn programs() -> Vec<String> {
    let corpus = std::fs::read_dir(repo().join("src/corpus")).unwrap().map(|e| e.unwrap());
    let corpus = corpus.filter(|e| e.path().is_dir()).map(|e| format!("src/corpus/{}", e.file_name().display()));
    let mut all: Vec<String> = corpus.chain(["pocs/todo-app/src", "pocs/platformer/src"].map(String::from)).collect();
    all.sort();
    assert!(all.len() > 200, "found only {} programs", all.len());
    all
}

/// Edit after edit: compared programs, kept results that were used, checks that ran.
fn walk(program: &str, edits: usize, seed: u64) -> [usize; 3] {
    let (dir, name) = (&repo().join(program), program.replace('/', "-"));
    let (libs, store, first) = (LibPath::for_project(dir), cache(&name), read_project(dir).unwrap());
    let mut rng = Rng::new(seed_for(seed, &name, 0));
    let mut now = first.clone();
    let mut count = [0; 3];
    // Most edits give no program, so a program that few of them fit ends the walk before its count.
    for _ in 0..edits * 40 {
        if count[0] == edits {
            break;
        }
        let next = if count[0] == 0 { now.clone() } else { edits::edit(&mut rng, &now) };
        if edits::grows_without_end(&next, &first) {
            continue;
        }
        let Some(p) = checked(dir, &libs, &next, &store) else { continue };
        let (index, all) = (Index::of(&p.prog, &Moves::default()), checks(&p.prog));
        let fresh = run(&p, &index, &all, CONFIG, &Store::Off);
        for digests in [true, false] {
            let kept = run(&p, &index, &all, Config { digests, ..CONFIG }, &store);
            let (says, should) = (said(&kept, digests), said(&fresh, digests));
            let both = says.iter().zip(&should).zip(&kept.report.checks);
            let differ = both.filter(|((says, should), c)| says != should && !by_an_earlier_run(c));
            let differ: String = differ.map(|((k, f), _)| format!("kept  {k}\nfresh {f}\n")).collect();
            if says.len() != should.len() || !differ.is_empty() {
                panic!("{}:\n{differ}", left_behind(&name, &next).display());
            }
            count[1] += usize::try_from(kept.cost.cached).unwrap();
            count[2] += usize::try_from(kept.cost.ran).unwrap();
        }
        count[0] += 1;
        // On from here, or back to the start: old results meet programs they are not of, and programs they are.
        now = if rng.chance(1, 6) { first.clone() } else { next };
    }
    eprintln!("{program}: {count:?}");
    count
}

/// Write a program where somebody can look at it.
fn left_behind(name: &str, texts: &Texts) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cache-{name}/program"));
    for (path, text) in texts {
        let file = dir.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    dir
}

/// The one mistake a cache must not make is a stale pass. Every third program, from the `first` on: a test each, so that
/// several machines can share them.
fn a_kept_result_is_the_one_a_run_gives(first: usize) {
    let edits = given("EDITS").map_or(EDITS, |n| usize::try_from(n).unwrap());
    let seed = given("WALK").unwrap_or(WALK);
    let share = |p: &str| match p {
        ENDLESS => edits.div_ceil(30),
        _ if SLOW.contains(&p) => edits.div_ceil(10),
        _ => edits,
    };
    // `OF=f23` walks from the programs of that name alone.
    let of = std::env::var("OF").unwrap_or_default();
    let mut programs: Vec<_> = programs().into_iter().filter(|p| p.contains(&of)).map(|p| (share(&p), p)).collect();
    // The slow ones take longest, so they start first.
    programs.sort();
    let programs: Vec<_> = programs.into_iter().skip(first).step_by(3).collect();
    let counts = pool::map(&programs, |(edits, program)| walk(program, *edits, seed));
    let [compared, cached, ran] = [0, 1, 2].map(|i| counts.iter().map(|c| c[i]).sum::<usize>());
    eprintln!("{compared} programs compared; {cached} results kept, {ran} checks run");
    // The test proves nothing where edits give no programs, or where nothing is ever kept.
    let asked = programs.iter().map(|(edits, _)| edits).sum::<usize>();
    assert!(asked == 0 || compared > asked / 2 && cached > ran, "{compared} programs, {cached} of {ran}");
}

#[test]
fn a_kept_result_is_the_one_a_run_gives_1() {
    a_kept_result_is_the_one_a_run_gives(0);
}

#[test]
fn a_kept_result_is_the_one_a_run_gives_2() {
    a_kept_result_is_the_one_a_run_gives(1);
}

#[test]
fn a_kept_result_is_the_one_a_run_gives_3() {
    a_kept_result_is_the_one_a_run_gives(2);
}
