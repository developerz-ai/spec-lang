//! The programs of `lir/vectors/world`, printed and run: every check ends as the model says, step by step and by digest.

#![allow(clippy::panic, clippy::unwrap_used)]

use spec_lang_emit_ruby::PRINTER;
use spec_lang_ir::{LibPath, load_sources_with};
use spec_lang_lir::{Lir, Printer, TestsMode, vectors};
use spec_lang_wire::Json;
use spec_lang_world::seed_for;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The programs and the file with their digests: `vectors/world`, or a directory that `vectors/wild.py` wrote.
fn world() -> (PathBuf, PathBuf) {
    match std::env::var_os("LIR_WORLD") {
        Some(dir) => (PathBuf::from(&dir), PathBuf::from(dir).join("digests.tsv")),
        None => (vectors().join("world"), vectors().join("digests.tsv")),
    }
}

fn vectors() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../lir/vectors")
}

fn programs(dir: &Path) -> Vec<(String, Lir)> {
    let paths = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path());
    let mut paths: Vec<PathBuf> = paths.filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    paths.sort();
    assert!(!paths.is_empty(), "no program in {}", dir.display());
    let json = |p: &PathBuf| Json::parse(&std::fs::read_to_string(p).unwrap()).unwrap();
    let name = |p: &PathBuf| p.file_stem().unwrap().to_string_lossy().into_owned();
    paths.iter().map(|p| (name(p), vectors::world(&json(p)).unwrap_or_else(|e| panic!("{e}")))).collect()
}

/// By seed and name.
fn digests(file: &Path) -> BTreeMap<(u64, String), String> {
    let text = std::fs::read_to_string(file).unwrap();
    let row = |l: &str| match l.split('\t').collect::<Vec<_>>()[..] {
        [name, digest] => ((0, name.to_string()), digest.to_string()),
        [seed, name, digest] => ((seed.parse().unwrap(), name.to_string()), digest.to_string()),
        _ => panic!("no digest: {l}"),
    };
    text.lines().map(row).collect()
}

/// Reads each line `bin/test` gives: the check, how it ended, what it saw or why not.
const READ: &str = r##"require "json"
IO.popen(["ruby", "-w", File.join(__dir__, "bin/test"), *ARGV]).each_line do |line|
  check = JSON.parse(line)
  why = check["why"].to_s.tr("\n\t", "  ")
  status = check["status"].sub("blocked", "fail")
  puts [check["check"], check["digest"] || "#{status} #{why[/\A(E-[A-Z-]+|F-BLOCKED)/] || why}"].join("\t")
end
"##;

/// Prints the program into a folder of its own and runs its checks: each with its digest, or how else it ended.
/// What Ruby complains about is a check too, with no name.
fn run(folder: &str, lir: &Lir, seed: u64, traces: u32) -> Vec<(String, String)> {
    let files = PRINTER.tests(lir, &TestsMode::default()).unwrap_or_else(|ds| panic!("{folder}: {ds:?}"));
    let into = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-ruby-world").join(folder);
    let _ = std::fs::remove_dir_all(&into);
    for file in files {
        let path = into.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.bytes).unwrap();
    }
    std::fs::write(into.join("read.rb"), READ).unwrap();
    let mut ruby = Command::new("ruby");
    ruby.arg(into.join("read.rb")).args(["--jobs", "1", "--traces", &traces.to_string(), "--seed", &seed.to_string()]);
    let ran = ruby.output().unwrap();
    let complaints = String::from_utf8_lossy(&ran.stderr);
    let complaints = (!complaints.is_empty()).then(|| (String::new(), complaints.into_owned()));
    let said = String::from_utf8_lossy(&ran.stdout);
    let checks = said.lines().map(|l| l.split_once('\t').unwrap()).map(|(c, saw)| (c.to_string(), saw.to_string()));
    checks.chain(complaints).collect()
}

#[test]
fn every_check_ends_as_the_model_says() {
    judge(world());
}

/// The same of what not every printer prints.
#[test]
fn what_is_ahead_ends_as_the_model_says() {
    let ahead = vectors().join("ahead");
    judge((ahead.clone(), ahead.join("digests.tsv")));
}

fn judge((dir, file): (PathBuf, PathBuf)) {
    let wanted = digests(&file);
    let seeds: BTreeSet<u64> = wanted.keys().map(|(seed, _)| *seed).collect();
    // Each check that is judged, and what is wrong with it.
    let judged = |name: &str, lir: &Lir| {
        let mut all = Vec::new();
        for seed in &seeds {
            for (check, saw) in run(&format!("{name}-{seed}"), lir, *seed, 1) {
                // What a test of a file says it gives is of seed 0.
                if *seed > 0 && saw.contains(' ') && !saw.contains(" E-") {
                    continue;
                }
                let want = wanted.get(&(*seed, check.clone())).map_or("no such check", String::as_str);
                all.push((saw != want).then(|| format!("{name}, {check} of seed {seed}: {want}, not {saw}")));
            }
        }
        all
    };
    let all: Vec<_> = side_by_side(&dir, judged).into_iter().flatten().collect();
    let wrong: Vec<_> = all.iter().flatten().map(String::as_str).collect();
    assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), all.len(), wrong.join("\n"));
    assert_eq!(all.len(), wanted.len());
}

/// What `each` gives for every program of the directory, each on a thread of its own.
fn side_by_side<T: Send>(dir: &Path, each: impl Fn(&str, &Lir) -> T + Sync) -> Vec<T> {
    let each = &each;
    std::thread::scope(|scope| {
        let all: Vec<_> = programs(dir).into_iter().map(|(n, lir)| scope.spawn(move || each(&n, &lir))).collect();
        all.into_iter().map(|one| one.join().unwrap()).collect()
    })
}

/// Digests are of trace 0, which starts where calls have led; every other one starts in a drawn world.
#[test]
fn every_law_holds_in_many_traces() {
    let broken = |name: &str, lir: &Lir| {
        let laws: BTreeSet<&str> = lir.laws.iter().map(|law| law.info.name.as_str()).collect();
        let of_law = |check: &str| check.is_empty() || check.rsplit('.').next().is_some_and(|c| laws.contains(c));
        let ends = run(&format!("{name}-many"), lir, 0, 50);
        ends.into_iter().filter(|(check, saw)| of_law(check) && saw.contains(' ')).collect::<Vec<_>>()
    };
    let broken: Vec<_> = side_by_side(&world().0, broken).into_iter().flatten().collect();
    assert!(broken.is_empty(), "{broken:?}");
}

/// A law whose trace has a task that calls out is asked of planned faults too: `planned.tsv` has the digest of its first
/// trace and all the planned ones. Only a program made of its source says which laws these are.
#[test]
fn faults_are_planned_as_the_model_says() {
    let vectors = vectors();
    let said = std::fs::read_to_string(vectors.join("planned.tsv")).unwrap();
    let row =
        |l: &str| l.split_once('\t').map(|(law, rest)| (law.to_string(), rest.rsplit('\t').next().unwrap().into()));
    let wanted: BTreeMap<String, String> = said.lines().filter_map(row).collect();
    let libs = LibPath { dirs: vec![vectors.join("libs")], ..LibPath::default() };
    let mut ends = Vec::new();
    for name in ["outside", "retry", "tasks"] {
        let text = std::fs::read_to_string(vectors.join(format!("world/{name}.slg"))).unwrap();
        let program = load_sources_with(vec![(name.into(), format!("{name}.slg"), text)], &libs).unwrap();
        let program = spec_lang_check::check(program).unwrap_or_else(|f| panic!("{name}: {:?}", f.errors));
        ends.extend(run(&format!("{name}-planned"), &spec_lang_lir::lower(&program).unwrap(), 0, 1));
    }
    let of_law = |(check, _): &(String, String)| check.is_empty() || wanted.contains_key(check);
    assert_eq!(ends.into_iter().filter(of_law).collect::<BTreeMap<_, _>>(), wanted);
}

/// No source says `over: report` until a report does, so no program of `vectors/world` has it.
#[test]
fn a_task_over_its_budget_that_only_reports_goes_on() {
    let path = format!("{}/../lir/vectors/world/budget.json", env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(path).unwrap();
    let ends = |folder: &str, change: &[(&str, &str)]| {
        let source = change.iter().fold(source.clone(), |s, (from, to)| s.replace(from, to));
        run(folder, &vectors::world(&Json::parse(&source).unwrap()).unwrap(), 0, 1)
    };
    let without = ends("budget-none", &[("\"within\"", "\"no\"")]);
    assert_eq!(ends("budget-report", &[("\"stop\"", "\"report\""), ("\"refuse\"", "\"report\"")]), without);
    assert_ne!(ends("budget-as-it-is", &[]), without);
}

/// The world of every trace has a seed of its own, of the law and the number of the trace. No digest sees it: they are of
/// trace 0.
#[test]
fn every_trace_has_a_seed_for_its_world() {
    let path = format!("{}/../lir/vectors/world/clock.json", env!("CARGO_MANIFEST_DIR"));
    let lir = vectors::world(&Json::parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap();
    run("clock-seeds", &lir, 0, 1);
    let script = r##"
require "./test/checks"
Spec::Testing::Scheduler.prepend(Module.new { def seed(number) = super.tap { warn number } })
Spec::Testing::Runner.run(%w[--jobs 1 --seed 5 --traces 4])
"##;
    let into = Path::new(env!("CARGO_TARGET_TMPDIR")).join("emit-ruby-world/clock-seeds");
    let out = Command::new("ruby").current_dir(into).args(["-e", script]).output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    let seeds: Vec<u64> = said.lines().map(|l| l.parse().unwrap_or_else(|_| panic!("{said}"))).collect();
    let wanted: Vec<u64> = (0..4).map(|i| seed_for(5, "clock.w1#world", i)).collect();
    assert!(seeds.windows(4).any(|four| four == wanted), "{wanted:?} in {seeds:?}");
}
