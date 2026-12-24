//! What `fill` finds again: the body of each `fn` with `@cases` is cut out of a real program, and looked for from what is
//! left of it. The table of `src/README.md` is what `FILL_EVERY=1 FILL_ALL=1` prints, `FILL_PART=2/4` the second quarter
//! of it; without them a run takes some of the programs that the gate knows, and holds what is found, and in how many
//! steps, against what was found once.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use spec_lang_cache::Store;
use spec_lang_ir::{Body, DeclRef};
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use spec_lang_verbs::diff::diff;
use spec_lang_verbs::edit::propose;
use spec_lang_verbs::fill::{Filled, Tries, fill};
use spec_lang_verbs::{Loaded, Overlay, Project};
use spec_lang_world::parallel::{RunResult, first_failure};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Of so many bodies one is cut.
const EVERY: u64 = 13;

/// Of those that a run of the gate cuts, so many in a hundred are found again at least.
const AGAIN: usize = 50;

/// The steps that the search for one that is found may take, on the average.
const MOST: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Came {
    /// The first body does the same as the one that was cut.
    First,
    /// Another of those that are offered does.
    Among,
    /// Something passes, and it does something else: the program says too little.
    Other,
    Nothing,
}

struct Row {
    decl: String,
    came: Came,
    steps: u64,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The programs of `docs/idea/24-examples.md`, each in a folder of its own.
fn examples() -> Vec<(String, PathBuf)> {
    let text = std::fs::read_to_string(repo().join("docs/idea/24-examples.md")).unwrap();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fill-examples");
    let (mut found, mut title) = (Vec::new(), String::new());
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix("## ") {
            title = name.split(':').next().unwrap().trim().to_lowercase().replace(' ', "-");
        } else if line == "```slg" {
            let source: Vec<&str> = lines.by_ref().take_while(|l| *l != "```").collect();
            let dir = out.join(&title);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("example.slg"), source.join("\n")).unwrap();
            found.push((format!("examples: {title}"), dir));
        }
    }
    found
}

fn programs(all: bool) -> Vec<(String, PathBuf)> {
    let repo = repo();
    let corpus = std::fs::read_dir(repo.join("src/corpus")).unwrap().map(|e| e.unwrap().path());
    let mut dirs: Vec<PathBuf> = corpus.filter(|d| d.is_dir()).collect();
    if all {
        let pocs = std::fs::read_dir(repo.join("pocs")).unwrap().map(|e| e.unwrap().path().join("src"));
        dirs.extend(pocs.filter(|d| d.is_dir()));
    } else {
        dirs.extend(["pocs/todo-app/src", "pocs/platformer/src"].map(|d| repo.join(d)));
    }
    dirs.sort();
    let named = |d: PathBuf| (d.strip_prefix(&repo).unwrap().display().to_string(), d);
    let mut found: Vec<_> = dirs.into_iter().map(named).collect();
    found.extend(all.then(examples).into_iter().flatten());
    let only = std::env::var("FILL_ONLY").unwrap_or_default();
    found.into_iter().filter(|(name, _)| name.contains(&only)).collect()
}

/// A number that a body has whatever else there is, the same on every machine: FNV-1a of its program and its name.
fn number(program: &str, decl: &str) -> u64 {
    let hash = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    format!("{program} {decl}").bytes().fold(0xcbf2_9ce4_8422_2325, hash)
}

/// The program without the body of `d`, as an overlay.
fn cut(project: &Project, base: &Loaded<Checked>, d: DeclRef) -> Option<Overlay> {
    let p = &base.program.prog;
    let DeclRef::Fn(f) = d else { return None };
    let Body::Define(body) = &p.func(f).body else { return None };
    let file = p.sources.get(body.span.file)?;
    let (lo, hi) = (body.span.lo as usize, body.span.hi as usize);
    // `fn f() -> T { .. }` has no `=`, and a block behind one no `;`.
    let head = file.text[..lo].trim_end();
    let tail = file.text[hi..].trim_start().trim_start_matches(';');
    let text = format!("{} = ?cut_out;{tail}", head.trim_end_matches('='));
    Some(Overlay::from([(project.path_of(&file.path)?, Some(text))]))
}

/// Whether nothing was found on which the program with this body does something else than the one it was cut from.
fn is_alike(project: &Project, base: &Loaded<Checked>, cut: &Overlay, f: &Filled, i: usize, decl: &str) -> bool {
    let there = propose(project, cut, &f.bodies[i].edit).ok().and_then(|made| project.check(&made.edits).ok());
    let there = there.expect("what is offered checks");
    let d = there.program.prog.find_decl(decl).unwrap();
    let config = Config { jobs: 1, runs: 200, ..Config::default() };
    let found = diff(base, &there, &[d], config).unwrap();
    found.changed.iter().all(|c| c.witnesses.is_empty())
}

fn look(program: &str, project: &Project, base: &Loaded<Checked>, d: DeclRef) -> Option<Row> {
    let decl = base.program.prog.qualified(base.program.prog.info(d));
    let unwritten = cut(project, base, d)?;
    let without = match project.check(&unwritten) {
        Ok(without) => without,
        Err(why) => {
            println!("{program} {decl}: not cut: {}", why.errors().first().map_or("", |d| d.message.as_str()));
            return None;
        }
    };
    let config = Config { jobs: 1, ..Config::default() };
    let start = Instant::now();
    let found = fill(project, &unwritten, &without, Some("cut_out"), Tries { config, ..Tries::default() }, &Store::Off);
    let millis = start.elapsed().as_millis();
    let found = match found {
        Ok(found) => found,
        // A type parameter is no type that somebody could write a body for.
        Err(why) => {
            println!("{program} {decl}: not asked: {why}");
            return None;
        }
    };
    let alike = (0..found.bodies.len()).find(|i| is_alike(project, base, &unwritten, &found, *i, &decl));
    let came = match alike {
        Some(0) => Came::First,
        Some(_) => Came::Among,
        None if found.bodies.is_empty() => Came::Nothing,
        None => Came::Other,
    };
    let body = found.bodies.get(alike.unwrap_or(0)).map(|b| b.body.replace('\n', " ")).unwrap_or_default();
    let row = Row { decl, came, steps: found.looked.steps };
    let asks = if found.questions.is_empty() { "" } else { " asks" };
    println!("{program} | {} | {came:?}{asks} | {body} | {} | {millis}", row.decl, row.steps);
    Some(row)
}

#[test]
fn bodies_are_found_again() {
    let every = std::env::var("FILL_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(EVERY);
    let all = std::env::var("FILL_ALL").is_ok();
    let part = std::env::var("FILL_PART").unwrap_or_else(|_| "1/1".to_string());
    again(every, all, &part);
}

fn again(every: u64, all: bool, part: &str) {
    let (part, parts) = part.split_once('/').expect("FILL_PART is as 2/4");
    let (part, parts): (u64, u64) = (part.parse().unwrap(), parts.parse().unwrap());
    let is_picked = |n: u64| n.is_multiple_of(every) && n / every % parts + 1 == part;
    let mut cuts = Vec::new();
    for (name, dir) in programs(all) {
        // Many programs of the corpus are there to be refused; what is left out is said.
        let Ok(project) = Project::open(&dir) else {
            println!("{name}: not opened");
            continue;
        };
        let Ok(base) = project.check(&Overlay::new()) else {
            println!("{name}: does not check");
            continue;
        };
        let p = &base.program.prog;
        let has_cases = |d: &DeclRef| matches!(d, DeclRef::Fn(f) if !p.func(*f).cases.is_empty());
        let picked = p.own().filter(has_cases).filter(|d| is_picked(number(&name, &p.qualified(p.info(*d)))));
        cuts.extend(picked.map(|d| (name.clone(), dir.clone(), p.qualified(p.info(d)))));
    }
    let rows = std::sync::Mutex::new(Vec::new());
    let count = u32::try_from(cuts.len()).unwrap();
    // Beside other parts each has one, so that the times are those of one search.
    let jobs = if parts > 1 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(4)) };
    let run = |i: u32| {
        let (name, dir, decl) = &cuts[i as usize];
        let project = Project::open(dir).unwrap();
        let base = project.check(&Overlay::new()).unwrap();
        let d = base.program.prog.find_decl(decl).unwrap();
        let row = look(name, &project, &base, d);
        rows.lock().unwrap().extend(row);
        RunResult::<()> { tally: 0, failure: None, record: None }
    };
    first_failure(count, jobs, || (), |(), i| run(i));
    let rows: Vec<Row> = rows.into_inner().unwrap();
    let of = |came: Came| rows.iter().filter(|r| r.came == came).count();
    let [first, among, other, nothing] = [Came::First, Came::Among, Came::Other, Came::Nothing].map(of);
    println!("{} cut: {first} first, {among} among, {other} other, {nothing} nothing", rows.len());
    if every == EVERY && !all {
        assert!((first + among) * 100 >= rows.len() * AGAIN, "{first} and {among} of {}", rows.len());
        let found = || rows.iter().filter(|r| matches!(r.came, Came::First | Came::Among));
        let steps: u64 = found().map(|r| r.steps).sum();
        let each = found().map(|r| (&r.decl, r.steps)).collect::<Vec<_>>();
        assert!(steps <= MOST * each.len() as u64, "{steps} steps for {}: {each:?}", each.len());
    }
}
