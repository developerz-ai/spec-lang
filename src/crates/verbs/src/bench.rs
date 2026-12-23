//! `bench`: what the checks of one program cost the interpreter, and what they cost in each language they are printed in.
//!
//! Every side runs the same: all checks with one seed, one after another, in one process that is built already. How fast
//! a wrong answer comes says nothing, so a side has a time only when it answers each check as the interpreter does,
//! digest included. What is counted is processor time, which other work on the machine changes little.

use crate::build::{self, Target};
use crate::reply::{Diagnostics, Reply};
use crate::{Loaded, doctor};
use spec_lang_cache::Store;
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What `bin/test` of each language starts once nothing is left to build.
const STARTS: [(&str, &[&str]); 4] = [
    ("rust", &["target/release/checks"]),
    ("ts", &["bun", "test/run.ts"]),
    ("ruby", &["ruby", "bin/test"]),
    ("cpp", &["build/checks"]),
];

/// Runs its arguments, then says on the last line of the errors what they took.
const TIMED: &str = "\"$@\"; code=$?; times >&2; exit $code";

/// What is compared, and how.
#[derive(Debug)]
pub struct Asked<'a> {
    /// The command `spec-lang`, and the project it is to test.
    pub interpreter: &'a Path,
    pub project: &'a Path,
    /// None: every language.
    pub targets: Vec<Target>,
    pub times: usize,
    pub config: Config,
    /// Each language is printed into a directory of its name in it.
    pub out: &'a Path,
}

#[derive(Debug)]
pub struct Bench {
    pub checks: usize,
    pub interpreter: Vec<f64>,
    pub sides: Vec<Side>,
    pub config: Config,
}

#[derive(Debug)]
pub struct Side {
    pub target: &'static str,
    pub ended: Ended,
}

#[derive(Debug, PartialEq)]
pub enum Ended {
    /// The processor seconds that building took, as far as it was not built, and those of each run.
    Ran { built: f64, runs: Vec<f64> },
    /// It was not run: the printer refuses the program, or a tool is not here.
    Not(String),
    /// It does not build, or does not answer as the interpreter does.
    Wrong(String),
}

/// What each check saw, by its name.
type Answers = BTreeMap<String, String>;

/// Time every side, in turn, and tell `said` what is under way. The error is why there is nothing to compare.
pub fn run(
    loaded: &Loaded<Checked>,
    asked: &Asked<'_>,
    store: &Store,
    said: &mut dyn FnMut(&str),
) -> Result<Bench, String> {
    let c = asked.config;
    let samples = [("--seed", c.seed), ("--runs", c.runs.into()), ("--traces", c.traces.into())];
    let mut sampling: Vec<String> = samples.iter().flat_map(|(flag, n)| [flag.to_string(), n.to_string()]).collect();
    sampling.extend(["--steps".into(), c.steps.to_string()]);

    let [spec_lang, project] = [asked.interpreter, asked.project].map(|p| p.display().to_string());
    let mut interpret = vec![spec_lang, "test".into(), project];
    interpret.extend(["--no-cache", "--json", "--digests", "--jobs", "1"].map(String::from));
    interpret.extend(sampling.iter().cloned());
    let here = Path::new(".");
    said("the interpreter");
    let first = timed(here, &interpret)?;
    let expected = interpreted(&first.out)?;

    let targets = if asked.targets.is_empty() { Target::all().collect() } else { asked.targets.clone() };
    let mut sides = Vec::new();
    for target in targets.into_iter().map(Target::first_name) {
        said(&format!("{}: building", target.name));
        let (dir, ended) = (asked.out.join(target.name), prepared(loaded, target, asked.out, &sampling, store));
        sides.push((Side { target: target.name, ended }, dir));
    }
    let mut interpreter = Vec::new();
    for turn in 1..=asked.times {
        said(&format!("run {turn} of {}", asked.times));
        interpreter.push(timed(here, &interpret)?.seconds);
        for (side, dir) in &mut sides {
            let Ended::Ran { runs, .. } = &mut side.ended else { continue };
            let start = STARTS.iter().filter(|(t, _)| *t == side.target).flat_map(|(_, start)| *start);
            let command: Vec<String> = start.map(|s| s.to_string()).chain(sampling.iter().cloned()).collect();
            match timed(dir, &command).and_then(|ran| agrees(&expected, &ran).map(|()| ran.seconds)) {
                Ok(seconds) => runs.push(seconds),
                Err(why) => side.ended = Ended::Wrong(why),
            }
        }
    }
    let mut sides: Vec<Side> = sides.into_iter().map(|(side, _)| side).collect();
    for side in &mut sides {
        if let Ended::Ran { built, runs } = &mut side.ended {
            // `bin/test` has built it and run it once.
            *built = (*built - median(runs)).max(0.0);
        }
    }
    Ok(Bench { checks: expected.len(), interpreter, sides, config: c })
}

/// Prints the checks for `target` and runs `bin/test` once, which builds them.
fn prepared(loaded: &Loaded<Checked>, target: Target, out: &Path, sampling: &[String], store: &Store) -> Ended {
    let lacks = doctor::tools().into_iter().filter(|f| f.target == target.name);
    if let Some(why) = lacks.filter_map(|f| Some(format!("{} {}", f.tool, f.lacks?))).next() {
        return Ended::Not(why);
    }
    let dir = out.join(target.name);
    let built = build::tests(loaded, target, &dir, store);
    if let Some(d) = built.errors.first() {
        return Ended::Not(format!("{}: {}", d.code, d.message));
    }
    let command: Vec<String> = ["bin/test".to_string()].into_iter().chain(sampling.iter().cloned()).collect();
    match timed(&dir, &command) {
        Ok(ran) if ran.code == 0 => Ended::Ran { built: ran.seconds, runs: Vec::new() },
        Ok(ran) => {
            Ended::Wrong(format!("`{}` ends with {}: {}", dir.join("bin/test").display(), ran.code, ran.last_line()))
        }
        Err(why) => Ended::Wrong(why),
    }
}

/// How one command ended.
struct Ran {
    code: i32,
    out: String,
    err: String,
    /// Those of it and of all that it started, for itself and in the system.
    seconds: f64,
}

impl Ran {
    fn last_line(&self) -> &str {
        self.err.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("it says nothing")
    }
}

fn timed(dir: &Path, command: &[String]) -> Result<Ran, String> {
    let mut bash = Command::new("bash");
    let ran = bash.args(["-c", TIMED, "bench"]).args(command).current_dir(dir).stdin(Stdio::null()).output();
    let ran = ran.map_err(|e| format!("`bash`, which measures, does not run: {e}"))?;
    let said = String::from_utf8_lossy(&ran.stderr).into_owned();
    // The shell's own time, then that of what it started.
    let mut lines: Vec<&str> = said.lines().collect();
    let seconds = lines.pop().and_then(seconds).ok_or("`times` of bash does not say what a command took")?;
    lines.pop();
    let (code, out) = (ran.status.code().unwrap_or(-1), String::from_utf8_lossy(&ran.stdout).into_owned());
    Ok(Ran { code, out, err: lines.join("\n"), seconds })
}

/// `0m1.250s 0m0.040s`, for itself and in the system, is 1.29. Some languages write the point as a comma.
fn seconds(line: &str) -> Option<f64> {
    let one = |word: &str| {
        let (minutes, seconds) = word.strip_suffix('s')?.split_once('m')?;
        Some(minutes.parse::<f64>().ok()? * 60.0 + seconds.replace(',', ".").parse::<f64>().ok()?)
    };
    match line.split_whitespace().map(one).collect::<Option<Vec<f64>>>()?.as_slice() {
        [own, system] => Some(own + system),
        _ => None,
    }
}

/// What the interpreter answers; an error when not every check passes.
fn interpreted(out: &str) -> Result<Answers, String> {
    let reply = Json::parse(out).map_err(|_| "the interpreter's reply is no JSON")?;
    let checks = reply.get("result").and_then(|r| r.get("checks")).and_then(Json::as_arr);
    let checks = checks.filter(|c| !c.is_empty()).ok_or("the program has no check: there is nothing to run")?;
    answers(checks).map_err(|(name, status)| {
        format!("{name} is {status}: only of a program whose checks all pass is the time of one side that of another")
    })
}

/// Whether a printed program that `ran` answered as expected; else the first difference.
fn agrees(expected: &Answers, ran: &Ran) -> Result<(), String> {
    let lines: Vec<Json> = ran.out.lines().filter_map(|l| Json::parse(l).ok()).collect();
    let found =
        answers(&lines).map_err(|(name, status)| format!("{name} is {status}, and passes in the interpreter"))?;
    for (name, digest) in expected {
        match found.get(name) {
            Some(saw) if saw == digest => {}
            Some(saw) => return Err(format!("{name} saw {saw}, and {digest} in the interpreter")),
            None => return Err(format!("{name} has no answer: {}", ran.last_line())),
        }
    }
    match found.keys().find(|name| !expected.contains_key(*name)) {
        Some(more) => Err(format!("{more} is no check of the interpreter")),
        None => Ok(()),
    }
}

/// The digest of each check; the first that does not pass, with what it is instead.
fn answers(checks: &[Json]) -> Result<Answers, (String, String)> {
    let mut out = Answers::new();
    for c in checks {
        let text = |key: &str| c.get(key).and_then(Json::as_str).unwrap_or_default().to_string();
        let (name, status) = (text("check"), text("status"));
        if status != "pass" {
            return Err((name, status));
        }
        out.insert(name, text("digest"));
    }
    Ok(out)
}

/// The one in the middle; of an even number the lower of the two.
pub fn median(runs: &[f64]) -> f64 {
    let mut runs = runs.to_vec();
    runs.sort_by(f64::total_cmp);
    runs.get(runs.len().saturating_sub(1) / 2).copied().unwrap_or(0.0)
}

impl Bench {
    /// Whether each side that was run answered right.
    pub fn ok(&self) -> bool {
        !self.sides.iter().any(|s| matches!(s.ended, Ended::Wrong(_)))
    }

    pub fn reply(&self, loaded: &Loaded<Checked>) -> Reply {
        let number = |x: f64| Json::number(&format!("{x:.3}"));
        let runs = |o: Object, runs: &[f64]| {
            o.set("seconds", number(median(runs))).set("runs", runs.iter().map(|x| number(*x)).collect::<Json>())
        };
        let side = |s: &Side| {
            let o = Object::new().set("side", s.target);
            match &s.ended {
                Ended::Ran { built, runs: all } => runs(o.set("built", number(*built)), all),
                Ended::Not(why) => o.set("not", why),
                Ended::Wrong(why) => o.set("wrong", why),
            }
        };
        let interpreter = runs(Object::new().set("side", "interpreter"), &self.interpreter);
        let sides: Json = [interpreter].into_iter().chain(self.sides.iter().map(side)).collect();
        let c = &self.config;
        let settings =
            Object::new().set("seed", c.seed).set("runs", c.runs).set("traces", c.traces).set("steps", c.steps);
        let result = Object::new().set("checks", self.checks).set("settings", settings).set("sides", sides);
        Reply::about(loaded, "bench", self.ok(), result, Diagnostics::default())
    }
}

/// Where a project's sides are printed when nobody says.
pub fn beside(project: &Path) -> PathBuf {
    project.join("out").join("bench")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::{Overlay, Project};

    #[test]
    fn what_bash_says_is_read() {
        assert_eq!(seconds("0m1.250s 0m0.250s"), Some(1.5));
        assert_eq!(seconds("2m1,500s 0m0,000s"), Some(121.5));
        for no in ["", "1.250s 0.250s", "0m1.250s", "0m1.250s 0m0.250s 0m0.1s", "command not found"] {
            assert_eq!(seconds(no), None, "{no}");
        }
        let took = timed(Path::new("."), &["bash", "-c", "echo out; echo err >&2; exit 3"].map(String::from)).unwrap();
        assert_eq!((took.code, took.out.as_str(), took.last_line()), (3, "out\n", "err"));
        assert!(took.seconds < 10.0);
    }

    #[test]
    fn the_median_is_a_run() {
        for (runs, middle) in [(vec![3.0, 1.0, 2.0], 2.0), (vec![4.0, 1.0], 1.0), (vec![5.0], 5.0), (vec![], 0.0)] {
            assert_eq!(median(&runs), middle, "{runs:?}");
        }
    }

    /// A side that is fast because it is wrong has no time.
    #[test]
    fn every_answer_has_to_be_the_interpreters() {
        let line = |name: &str, status: &str, saw: &str| {
            format!("{{\"check\":\"{name}\",\"status\":\"{status}\",\"digest\":\"{saw}\"}}\n")
        };
        let (a, b) = (line("m.a", "pass", "1"), line("m.b", "pass", "2"));
        let expected = interpreted(&format!("{{\"result\":{{\"checks\":[{},{}]}}}}", a.trim(), b.trim())).unwrap();
        let said = |out: String| {
            agrees(&expected, &Ran { code: 0, out, err: "Killed".into(), seconds: 1.0 }).err().unwrap_or_default()
        };
        assert_eq!(said(format!("{b}{a}")), "");
        assert_eq!(said(a.clone()), "m.b has no answer: Killed");
        assert_eq!(said(a.clone() + &line("m.b", "pass", "3")), "m.b saw 3, and 2 in the interpreter");
        assert_eq!(said(a.clone() + &line("m.b", "fail", "")), "m.b is fail, and passes in the interpreter");
        assert_eq!(said(format!("{a}{b}{}", line("m.c", "pass", "3"))), "m.c is no check of the interpreter");
        let red = format!("{{\"result\":{{\"checks\":[{}]}}}}", line("m.a", "fail", "").trim());
        assert!(interpreted(&red).unwrap_err().starts_with("m.a is fail: "));
        assert!(interpreted("{\"result\":{\"checks\":[]}}").unwrap_err().contains("no check"));
    }

    /// What is started here is what `bin/test` starts, in every language.
    #[test]
    fn each_language_starts_as_its_script_does() {
        let dir = std::env::temp_dir().join(format!("spec-lang-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.slg"), "@cases(1 -> 2)\nfn next(n: Int) -> Int = n + 1;\n").unwrap();
        let loaded = Project::open(&dir).and_then(|p| p.check(&Overlay::new())).unwrap();
        for target in Target::all() {
            let (_, start) = STARTS.iter().find(|(t, _)| *t == target.name).expect(target.name);
            let out = dir.join("out").join(target.name);
            assert!(build::tests(&loaded, target, &out, &Store::Off).errors.is_empty());
            let script = std::fs::read_to_string(out.join("bin/test")).unwrap();
            let is_script = script.starts_with(&format!("#!/usr/bin/env {}\n", start[0])) && start[1..] == ["bin/test"];
            assert!(is_script || script.contains(&start.join(" ")), "{}: {script}", target.name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
