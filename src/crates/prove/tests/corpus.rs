//! Every program of the corpus, and the todo app: how many of its claims are known, and how. `corpus.tsv` has the counts,
//! `laws.tsv` each law; `BLESS=1` writes them anew. A count that falls is a prover that got worse, one that rises a table
//! to write anew, and so is a program or a law without a row, or a row that nothing has the name of. No program may show a
//! defect of the toolchain, and no law that is shown may be one that `test` does not pass. No row mends that. The other
//! proofs of concept take minutes each and are in no test. `ONLY=<program>,<program>` asks these alone and holds or writes
//! their rows, in seconds: for whoever has written one.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout)]

use spec_lang_lir::eval::{Config, Status, run_all};
use spec_lang_lir::node::Via;
use spec_lang_lir::{CheckKind, Lir, Prim};
use spec_lang_prove::law::{self, LawReport, Standing};
use spec_lang_prove::run::{Level, Options, Report, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const HEAD: &str = "program\tproven\trefuted\tunknown\tnot looked into\n";
const LAWS: &str = "law\tknown\n";

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The programs that `ONLY` names.
fn only() -> Option<Vec<String>> {
    Some(std::env::var("ONLY").ok()?.split(',').map(String::from).collect())
}

/// Each program with its name.
fn programs() -> Vec<(String, PathBuf)> {
    let read = std::fs::read_dir(here("../../corpus")).unwrap().map(|e| e.unwrap());
    let mut all: Vec<_> = read.map(|e| (e.file_name().into_string().unwrap(), e.path())).collect();
    all.retain(|(_, path)| path.is_dir());
    assert!(all.len() > 200, "found only {} programs", all.len());
    all.sort();
    all.push(("todo-app".into(), here("../../../pocs/todo-app/src")));
    if let Some(only) = only() {
        all.retain(|(name, _)| only.contains(name));
        assert_eq!(all.len(), only.len(), "ONLY={} names what is no program", only.join(","));
    }
    all
}

/// A program as the command has it, through the whole check stage: that settles where a value becomes somebody's own.
/// `None` for one that the check or the LIR refuses.
fn lowered(dir: &Path) -> Option<(Checked, Lir)> {
    let checked = spec_lang_check::check(spec_lang_ir::load_project(dir).ok()?).ok()?;
    let lir = spec_lang_lir::lower(&checked).ok()?;
    Some((checked, lir))
}

/// The reports of a program; `None` for one that never starts.
fn reports(dir: &Path, jobs: usize) -> Option<Vec<Report>> {
    let (checked, lir) = lowered(dir)?;
    let options = Options { jobs, stops: true, ..Options::default() };
    prove(&checked.prog, &lir, &declarations(&checked.prog, &lir), options).ok()
}

/// A law that is not shown in so many steps is seldom shown in more, and there are many.
const LAW_STEPS: u32 = 1_000;

/// The laws of a program, with its claims ruled on before, as the command does it.
fn law_reports(dir: &Path, jobs: usize) -> Option<Vec<LawReport>> {
    let (checked, lir) = lowered(dir)?;
    let claims = reports(dir, jobs)?;
    let options = Options { jobs, steps: LAW_STEPS, stops: true, ..Options::default() };
    Some(law::prove(&checked.prog, &lir, &law::laws(&checked.prog, &lir), &claims, options))
}

/// What `f` gives for each program that it gives something for, in the order of their names.
fn each_program<T: Send>(f: impl Fn(&Path) -> Option<T> + Sync) -> Vec<(String, T)> {
    let all = programs();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(BTreeMap::new());
    let work = || {
        while let Some((name, dir)) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            let from = Instant::now();
            let Some(of) = f(dir) else { continue };
            // Seen when the test fails, or takes too long.
            println!("{:>7.1?}  {name}", from.elapsed());
            done.lock().unwrap().insert(name.clone(), of);
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            s.spawn(|| with_stack(work));
        }
    });
    done.into_inner().unwrap().into_iter().collect()
}

/// What no run may show.
fn defects(r: &Report) -> Vec<String> {
    let refused = r.refused.iter().map(|k| format!("the kernel did not take {k}"));
    let wrong = r.audit.wrong.iter().map(|w| format!("{}: {w}", r.name));
    wrong
        .chain(r.unsound.iter().map(|u| format!("{} is proven and {} breaks it", u.claim, u.by)))
        .chain(refused)
        .collect()
}

fn law_defects(l: &LawReport) -> Vec<String> {
    let refused = l.refused.iter().map(|k| format!("the kernel did not take {k}"));
    let wrong = l.wrong.iter().map(|w| format!("{}: {w}", l.name));
    wrong.chain(l.unsound.then(|| format!("{} is proven and broken", l.name))).chain(refused).collect()
}

/// The laws that are shown, proven or of a small world, and that `test` finds red or blocked: one of the two is wrong.
fn against_test(lir: &Lir, laws: &[LawReport]) -> Vec<String> {
    let tested = run_all(lir, Config::default()).into_iter().filter(|o| o.kind == CheckKind::Law);
    let red: BTreeMap<String, _> = tested.filter(|o| o.status != Status::Pass).map(|o| (o.name.clone(), o)).collect();
    let shown = laws.iter().filter(|l| matches!(l.standing, Standing::Proven { .. } | Standing::Bounded { .. }));
    let both = shown.filter_map(|l| Some((l, red.get(&l.name)?)));
    let says = |o: &spec_lang_lir::eval::CheckOutcome| o.diag.as_ref().map_or(String::new(), |d| d.message.clone());
    both.map(|(l, o)| format!("{} is {}, and `test` says {:?}: {}", l.name, l.standing.as_str(), o.status, says(o)))
        .collect()
}

/// What is said to a person with a name that stands nowhere in the program: of something that the LIR made, or of an
/// operation as the LIR calls it.
fn unwritten(lir: &Lir, said: impl Iterator<Item = String>) -> Vec<String> {
    let bodies = || lir.fns.iter().map(|f| &f.info).chain(lir.rules.iter().map(|r| &r.info));
    let made = bodies().filter(|i| i.via != Via::default()).flat_map(|i| [&i.qualified, &i.name]);
    let operations = Prim::ALL.iter().map(|op| op.name()).filter(|op| op.contains('.'));
    // A backend has a name of its own for a method and for an instance: `Page_encode`, `length_int`.
    let mangled = bodies().filter(|i| !i.qualified.ends_with(&i.name)).map(|i| &i.name);
    // The rule of a flow's deadlines has the name of the flow.
    let written = bodies().chain(lir.flows.iter().map(|f| &f.info)).filter(|i| i.via == Via::default());
    let written: BTreeSet<&str> =
        written.filter(|i| i.qualified.ends_with(&i.name)).flat_map(|i| [&*i.qualified, &*i.name]).collect();
    let names: BTreeSet<&str> =
        made.chain(mangled).map(String::as_str).chain(operations).filter(|name| !written.contains(name)).collect();
    let is_named = |said: &str| said.split('`').skip(1).step_by(2).any(|name| names.contains(name));
    said.filter(|said| is_named(said)).map(|said| format!("a name that the program does not have: {said}")).collect()
}

fn said_of_claims(r: &Report) -> Vec<String> {
    let whys = r
        .claims
        .iter()
        .filter_map(|c| if let Level::Unknown { why, .. } = &c.level { Some(why.clone()) } else { None });
    whys.chain(r.not_seen.iter().map(|n| n.says())).collect()
}

fn said_of_law(l: &LawReport) -> Vec<String> {
    let (Standing::Unknown { lack, open } | Standing::Bounded { lack, open, .. }) = &l.standing else {
        return Vec::new();
    };
    open.iter().map(|o| o.why.clone()).chain([lack.why.clone(), lack.helps.clone()]).collect()
}

fn row(name: &str, of: &[Report]) -> String {
    let count = |level| of.iter().map(|r| r.count(level)).sum::<usize>();
    let not_seen: usize = of.iter().map(|r| r.not_seen.len()).sum();
    format!("{name}\t{}\t{}\t{}\t{not_seen}\n", count("proven"), count("refuted"), count("unknown"))
}

fn law_row(program: &str, l: &LawReport) -> String {
    let known = match &l.standing {
        Standing::Proven { by, .. } => format!("proven by {}", by.as_str()),
        Standing::Bounded { bound, .. } => bound.to_string(),
        other => other.as_str().to_string(),
    };
    format!("{program}/{}\t{known}\n", l.name)
}

/// What differs between the rows that a file keeps and those of now, by their names.
fn differences(kept: &str, now: &str) -> Vec<String> {
    fn rows(table: &str) -> BTreeMap<&str, &str> {
        table.lines().filter_map(|row| row.split_once('\t')).collect()
    }
    let (kept, now) = (rows(kept), rows(now));
    let changed = now.iter().filter_map(|(name, now)| match kept.get(name) {
        None => Some(format!("{name}: no row, now {now}")),
        Some(was) => (was != now).then(|| format!("{name}: {was} in its row, now {now}")),
    });
    let gone = kept
        .keys()
        .filter(|name| !now.contains_key(*name))
        .map(|name| format!("{name}: a row, and nothing of this name"));
    changed.chain(gone).collect()
}

/// The rows that a file keeps, with those of some programs as they are now, by the names of the programs.
fn with(kept: &str, now: &str, programs: &[String]) -> String {
    let program = |row: &str| row.split(['\t', '/']).next().unwrap().to_string();
    let (head, rows) = kept.split_once('\n').unwrap();
    let others = rows.lines().filter(|row| !programs.contains(&program(row)));
    let mut all: Vec<&str> = others.chain(now.lines().skip(1)).collect();
    all.sort_by_key(|row| program(row));
    all.iter().fold(format!("{head}\n"), |table, row| table + row + "\n")
}

/// The file has these rows and no others. With `BLESS=1` it is written first.
fn holds(file: &str, table: &str, defects: &[String]) {
    assert!(defects.is_empty(), "the prover is wrong here, and no row mends that:\n{}", defects.join("\n"));
    let path = here("tests").join(file);
    let table = &only().map_or(table.to_string(), |only| with(&std::fs::read_to_string(&path).unwrap(), table, &only));
    if std::env::var_os("BLESS").is_some_and(|v| v == "1") {
        std::fs::write(&path, table).unwrap();
    }
    let other = differences(&std::fs::read_to_string(&path).unwrap(), table);
    let how = "BLESS=1 cargo test -p spec-lang-prove --test corpus";
    let how = only().map_or(how.to_string(), |only| format!("ONLY={} {how}", only.join(",")));
    assert!(other.is_empty(), "if {file} should say this, `{how}` in src/ writes it:\n{}", other.join("\n"));
}

#[test]
fn a_table_says_what_changed_what_has_no_row_and_what_is_gone() {
    let kept = "a\t1\nb\t2\nc\t3\n";
    assert_eq!(differences(kept, kept), Vec::<String>::new());
    let says = differences(kept, "a\t1\nb\t4\nd\t5\n");
    assert_eq!(says, ["b: 2 in its row, now 4", "d: no row, now 5", "c: a row, and nothing of this name"]);
}

#[test]
fn a_table_takes_the_rows_of_some_programs_in_their_places() {
    let kept = "law\tknown\na/m.z\t1\na/m.b\t2\nc/m.x\t3\nd/m.x\t4\n";
    let now = |rows: &str| format!("law\tknown\n{rows}");
    let of =
        |names: &[&str], rows: &str| with(kept, &now(rows), &names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
    assert_eq!(of(&["b"], "b/m.y\t9\n"), now("a/m.z\t1\na/m.b\t2\nb/m.y\t9\nc/m.x\t3\nd/m.x\t4\n"));
    assert_eq!(of(&["a", "c"], "a/m.z\t7\n"), now("a/m.z\t7\nd/m.x\t4\n"));
    assert_eq!(of(&["a"], "a/m.z\t1\na/m.b\t2\n"), kept);
}

#[test]
fn every_program_is_known_as_the_table_says() {
    let all = each_program(|dir| {
        let of = reports(dir, 1)?;
        let mut wrong: Vec<String> = of.iter().flat_map(defects).collect();
        wrong.extend(unwritten(&lowered(dir)?.1, of.iter().flat_map(said_of_claims)));
        Some((of, wrong))
    });
    let table: String = all.iter().map(|(name, (of, _))| row(name, of)).collect();
    let wrong = all.iter().flat_map(|(name, (_, wrong))| wrong.iter().map(move |d| format!("{name}: {d}")));
    holds("corpus.tsv", &(HEAD.to_string() + &table), &wrong.collect::<Vec<_>>());
}

#[test]
fn every_law_is_known_as_the_table_says() {
    let all = each_program(|dir| {
        let laws = law_reports(dir, 1)?;
        let mut wrong: Vec<String> = laws.iter().flat_map(law_defects).collect();
        let lir = lowered(dir)?.1;
        wrong.extend(against_test(&lir, &laws));
        wrong.extend(unwritten(&lir, laws.iter().flat_map(said_of_law)));
        Some((laws, wrong))
    });
    let mut table = LAWS.to_string();
    for (name, l) in all.iter().flat_map(|(name, (of, _))| of.iter().map(move |l| (name, l))) {
        table += &law_row(name, l);
        print!("{}", law_row(name, l));
        if let Standing::Unknown { lack, open } | Standing::Bounded { lack, open, .. } = &l.standing {
            println!("    {lack:?} {open:?}");
        }
        if let Standing::Refuted(broken) = &l.standing {
            println!("    {broken:?}");
        }
    }
    let wrong = all.iter().flat_map(|(name, (_, wrong))| wrong.iter().map(move |d| format!("{name}: {d}")));
    holds("laws.tsv", &table, &wrong.collect::<Vec<_>>());
}

#[test]
fn no_answer_depends_on_the_number_of_threads() {
    let answers = |jobs| {
        let dir = here("../../corpus/p01-seat-limits");
        let (of, laws) = with_stack(|| (reports(&dir, jobs).unwrap(), law_reports(&dir, jobs).unwrap()));
        let laws = laws.into_iter().map(|l| format!("{:?} {} {:?}", l.standing, l.held, l.rules));
        let claims = of.into_iter().map(|r| format!("{:?} {:?} {:?}", r.claims, r.audit, r.not_seen));
        claims.chain(laws).collect::<Vec<_>>()
    };
    assert_eq!(answers(1), answers(16));
}
