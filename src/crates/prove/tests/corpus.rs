//! Every program of the corpus, and the todo app: how many of its claims are known, and how. `corpus.tsv` has the counts;
//! `BLESS=1` writes it anew. A count that falls is a prover that got worse, one that rises a table to write anew. A
//! program without a row may have any counts, so that a new one needs no look at this table; no program may show a defect
//! of the toolchain. The other proofs of concept take minutes each and are in no test.
#![allow(clippy::unwrap_used, clippy::panic, clippy::print_stdout)]

use spec_lang_prove::run::{Options, Report, declarations, prove};
use spec_lang_types::Checked;
use spec_lang_world::stack::with_stack;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const HEAD: &str = "program\tproven\trefuted\tunknown\tnot looked into\n";

fn here(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// Each program with its name.
fn programs() -> Vec<(String, PathBuf)> {
    let read = std::fs::read_dir(here("../../corpus")).unwrap().map(|e| e.unwrap());
    let mut all: Vec<_> = read.map(|e| (e.file_name().into_string().unwrap(), e.path())).collect();
    all.retain(|(_, path)| path.is_dir());
    all.sort();
    all.push(("todo-app".into(), here("../../../pocs/todo-app/src")));
    all
}

/// The reports of a program; `None` for one that the LIR refuses, or that never starts.
fn reports(dir: &Path, jobs: usize) -> Option<Vec<Report>> {
    let checked = Checked::typed(spec_lang_ir::load_project(dir).ok()?).ok()?;
    let lir = spec_lang_lir::lower(&checked).ok()?;
    let options = Options { jobs, ..Options::default() };
    prove(&checked.prog, &lir, &declarations(&checked.prog, &lir), options).ok()
}

/// What no run may show.
fn defects(of: &[Report]) -> Vec<String> {
    let one = |r: &Report| {
        let refused = r.refused.iter().map(|k| format!("the kernel did not take {k}"));
        let wrong = r.audit.wrong.iter().map(|w| format!("{}: {w}", r.name));
        wrong.chain(r.unsound.iter().map(|k| format!("{k} is proven and broken"))).chain(refused).collect::<Vec<_>>()
    };
    of.iter().flat_map(one).collect()
}

fn row(name: &str, of: &[Report]) -> String {
    let count = |level| of.iter().map(|r| r.count(level)).sum::<usize>();
    let not_seen: usize = of.iter().map(|r| r.not_seen.len()).sum();
    format!("{name}\t{}\t{}\t{}\t{not_seen}\n", count("proven"), count("refuted"), count("unknown"))
}

#[test]
fn every_program_is_known_as_the_table_says() {
    let jobs = std::thread::available_parallelism().map_or(1, usize::from);
    let (table, defects) = with_stack(|| {
        let (mut table, mut wrong) = (HEAD.to_string(), Vec::new());
        for (name, dir) in programs() {
            let from = std::time::Instant::now();
            let Some(of) = reports(&dir, jobs) else { continue };
            // Seen when the test fails, or takes too long.
            println!("{:>7.1?}  {}", from.elapsed(), row(&name, &of).trim_end());
            wrong.extend(defects(&of).into_iter().map(|d| format!("{name}: {d}")));
            table += &row(&name, &of);
        }
        (table, wrong)
    });
    assert!(defects.is_empty(), "the prover is wrong here, and no row mends that:\n{}", defects.join("\n"));
    let path = here("tests/corpus.tsv");
    if std::env::var_os("BLESS").is_some_and(|v| v == "1") {
        std::fs::write(&path, &table).unwrap();
    }
    let kept = std::fs::read_to_string(&path).unwrap();
    let listed: BTreeMap<&str, &str> = kept.lines().filter_map(|row| row.split_once('\t')).collect();
    let counts = table.lines().filter_map(|row| row.split_once('\t'));
    let other: Vec<String> = counts
        .filter_map(|(name, now)| Some((name, now, listed.get(name).filter(|was| **was != now)?)))
        .map(|(name, now, was)| format!("{name}: {was} in {}, now {now}", path.display()))
        .collect();
    let how = "BLESS=1 cargo test -p spec-lang-prove --test corpus";
    assert!(other.is_empty(), "if this is as it should be, `{how}` in src/ writes the rows:\n{}", other.join("\n"));
}

#[test]
fn no_answer_depends_on_the_number_of_threads() {
    let answers = |jobs| {
        let of = with_stack(|| reports(&here("../../corpus/f15-map"), jobs).unwrap());
        of.into_iter().map(|r| format!("{:?} {:?} {:?}", r.claims, r.audit, r.not_seen)).collect::<Vec<_>>()
    };
    assert_eq!(answers(1), answers(16));
}
