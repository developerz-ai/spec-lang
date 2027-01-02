//! Refused programs: every case of `src/golden/<CODE>/<name>/` gets exactly
//! the diagnostics its `//~` marks name, and every registered code but the
//! reserved ones has a case.
//! The layout is in `src/golden/README.md`; `BLESS=1` rewrites `want.*`, and `GOLDEN=E-OPEN/division` asks those cases alone.

#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

#[path = "support/files.rs"]
mod files;
#[path = "support/pool.rs"]
mod pool;

use spec_lang_wire::{Json, shown};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A case that takes longer hangs: the slowest one needs a fraction of it.
const LIMIT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(2);

/// `E-OPEN/division`: a code and a program that must report it.
struct Case {
    code: String,
    name: String,
    dir: PathBuf,
}

/// Codes that no program gets here. Two are defects of the toolchain: a program that shows one is a reason to mend it.
/// `E-UNSUPPORTED` is what a target lacks, and a file `refused` in `src/corpus/` names it: a form of the language runs, or
/// is a mistake with a code that says what to write (`docs/decisions/020-the-language-of-1-0-is-closed.md`).
const NO_CASE: [&str; 3] = ["E-PROVE-AUDIT", "E-PROVE-UNSOUND", "E-UNSUPPORTED"];

/// A line of a case: the file, from the case's directory, and the line's number.
type Place = (String, u32);

/// A run of `spec-lang test` that ended with a verdict.
struct Verdict {
    green: bool,
    report: String,
}

/// One diagnostic of a `--json` reply.
struct Found {
    code: String,
    severity: String,
    message: String,
    /// `None` for a diagnostic about no text, as `E-LOAD`.
    place: Option<Place>,
}

fn cases() -> Vec<Case> {
    let dirs = |dir: &Path| files::entries(dir).into_iter().filter(|e| e.is_dir()).collect::<Vec<_>>();
    let name = |dir: &Path| dir.file_name().unwrap().to_string_lossy().into_owned();
    dirs(&files::repo("src/golden"))
        .iter()
        .flat_map(|code| dirs(code).into_iter().map(|dir| Case { code: name(code), name: name(&dir), dir }))
        .collect()
}

impl Case {
    /// Every way this case is not what its files say; an error when it has no verdict at all.
    fn check(&self, bless: bool) -> Result<Vec<String>, String> {
        let json = self.test(&["--json"])?;
        let human = self.test(&[])?;
        let reply = Json::parse(&json.report).map_err(|e| format!("not one JSON object: {e}: {}", json.report))?;
        let found = diagnostics(&reply)?;
        let mut wrong = self.against_marks(&found);
        if !found.iter().any(|d| d.code == self.code) {
            wrong.push(format!("reports no {}", self.code));
        }
        let fails = |d: &Found| d.severity != "warning" && d.code != "B-FOREIGN";
        if json.green == found.iter().any(fails) || json.green != human.green {
            wrong.push(format!("the exit code says green: {}", json.green));
        }
        if self.code.starts_with("W-") {
            let denied = self.test(&["--deny", "warnings"])?;
            let last = denied.report.lines().last().unwrap_or_default();
            if denied.green || !last.starts_with("red: ") || !last.contains(&self.code) {
                wrong.push(format!("under --deny warnings it is green: {}, and ends with `{last}`", denied.green));
            }
        }
        if !wrong.is_empty() {
            wrong.extend(found.iter().map(|d| format!("  {}: {}", d.code, d.message)));
        }
        wrong.extend(self.against_file("want.json", &reply.pretty(), bless));
        wrong.extend(self.against_file("want.txt", &human.report, bless));
        Ok(wrong)
    }

    /// The diagnostics against the marks, line by line. One without a place needs the directory's code.
    fn against_marks(&self, found: &[Found]) -> Vec<String> {
        let mut wrong = Vec::new();
        let want = self.marks();
        let mut got: BTreeMap<Place, Vec<&str>> = BTreeMap::new();
        for d in found {
            match &d.place {
                Some((file, line)) => {
                    let file = Path::new(file).strip_prefix(shown(&self.dir)).unwrap_or(Path::new(file));
                    got.entry((shown(file), *line)).or_default().push(&d.code);
                }
                None if d.code == self.code => {}
                None => wrong.push(format!("{} has no place", d.code)),
            }
        }
        got.values_mut().for_each(|codes| codes.sort());
        for place in want.keys().chain(got.keys()).collect::<BTreeSet<_>>() {
            let want = want.get(place).map_or("nothing".to_string(), |codes| codes.join(" "));
            let got = got.get(place).map_or("nothing".to_string(), |codes| codes.join(" "));
            if want != got {
                wrong.push(format!("{}:{}: marked {want}, reported {got}", place.0, place.1));
            }
        }
        wrong
    }

    /// The marks of every file: `//~ E-A E-B` at the end of a line.
    fn marks(&self) -> BTreeMap<Place, Vec<String>> {
        let mut out = BTreeMap::new();
        for file in files::walk(&self.dir, "slg") {
            let path = shown(file.strip_prefix(&self.dir).unwrap());
            let text = std::fs::read(&file).unwrap();
            for (line, text) in (1..).zip(String::from_utf8_lossy(&text).lines()) {
                let Some((_, codes)) = text.rsplit_once("//~") else { continue };
                let mut codes: Vec<String> = codes.split_whitespace().map(str::to_string).collect();
                codes.sort();
                out.insert((path.clone(), line), codes);
            }
        }
        out
    }

    /// A report against the file `name`, when the case has one.
    fn against_file(&self, name: &str, report: &str, bless: bool) -> Option<String> {
        let path = self.dir.join(name);
        let want = std::fs::read_to_string(&path).ok()?;
        let got = self.portable(report);
        if want == got {
            return None;
        }
        if bless {
            std::fs::write(&path, &got).unwrap();
            return None;
        }
        let same = want.lines().zip(got.lines()).take_while(|(a, b)| a == b).count();
        let line = |text: &str| text.lines().nth(same).unwrap_or("<the end>").to_string();
        Some(format!("{name}:{}: wants `{}`\n      got `{}`", same + 1, line(&want), line(&got)))
    }

    /// A report without this machine's paths and the run's time.
    fn portable(&self, report: &str) -> String {
        let report = report.replace(&shown(&self.dir), "<dir>").replace(&shown(files::repo("")), "<repo>");
        let lines = report.lines().map(|line| match line.rsplit_once(" in ") {
            Some((counts, _)) if counts.contains(" passed, ") && counts.contains(" blocked") => format!("{counts}\n"),
            _ => format!("{line}\n"),
        });
        lines.collect()
    }

    /// The program: the case's directory, or its `src/` when the case brings its own `libs/`.
    fn program(&self) -> PathBuf {
        if self.dir.join("libs").is_dir() { self.dir.join("src") } else { self.dir.clone() }
    }

    /// `spec-lang test` on the program, on one worker, or what `spec-lang edit` says to the case's `edit.json`, or
    /// `spec-lang prove` with the flags in the case's `prove`. A panic, a signal, a usage error and a hang are errors.
    fn test(&self, flags: &[&str]) -> Result<Verdict, String> {
        let request = std::fs::File::open(self.dir.join("edit.json")).ok();
        let prove = std::fs::read_to_string(self.dir.join("prove")).ok();
        let verb: Vec<&str> = match &prove {
            Some(flags) => ["prove"].into_iter().chain(flags.split_whitespace()).collect(),
            None if request.is_some() => vec!["edit", "-", "--dry-run", "--no-cache"],
            None => vec!["test", "--no-cache"],
        };
        let mut child = Command::new(env!("CARGO_BIN_EXE_spec-lang"))
            .args(verb)
            .arg(self.program())
            .args(["--jobs", "1"])
            .args(flags)
            .env_remove("SPEC_LANG_LIBS")
            .stdin(request.map_or(Stdio::null(), Stdio::from))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        std::thread::scope(|s| {
            let out = s.spawn(|| read(out));
            let err = s.spawn(|| read(err));
            let start = Instant::now();
            let status = loop {
                match child.try_wait().unwrap() {
                    Some(status) => break status,
                    None if start.elapsed() > LIMIT => {
                        child.kill().unwrap();
                        child.wait().unwrap();
                        return Err(format!("{flags:?}: still running after {} s", LIMIT.as_secs()));
                    }
                    None => std::thread::sleep(POLL),
                }
            };
            match status.code() {
                Some(code @ (0 | 1)) => Ok(Verdict { green: code == 0, report: out.join().unwrap() }),
                _ => Err(format!("{flags:?}: ended by {status}: {}", err.join().unwrap().trim())),
            }
        })
    }
}

fn read(mut pipe: impl Read) -> String {
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes).unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The diagnostics of a `--json` reply.
fn diagnostics(reply: &Json) -> Result<Vec<Found>, String> {
    let list = reply.get("diagnostics").and_then(Json::as_arr).ok_or("no `diagnostics`")?;
    let found = |d: &Json| {
        let text = |key: &str| Some(d.get(key)?.as_str()?.to_string());
        Some(Found { code: text("code")?, severity: text("severity")?, message: text("message")?, place: place(d) })
    };
    list.iter().map(found).collect::<Option<_>>().ok_or_else(|| format!("a diagnostic without its keys: {reply}"))
}

/// The file and line a diagnostic starts at.
fn place(d: &Json) -> Option<Place> {
    let span = d.get("span")?;
    let line = span.get("start")?.get("line")?.as_int()?;
    Some((span.get("file")?.as_str()?.to_string(), u32::try_from(line).ok()?))
}

#[test]
fn every_case_reports_exactly_what_it_marks() {
    let bless = std::env::var_os("BLESS").is_some_and(|v| v == "1");
    let part = std::env::var("GOLDEN").unwrap_or_default();
    let cases: Vec<Case> = cases().into_iter().filter(|c| format!("{}/{}", c.code, c.name).contains(&part)).collect();
    assert!(!cases.is_empty(), "GOLDEN={part}: no case of src/golden/ has that in its name");
    let wrong: Vec<String> = pool::map(&cases, |case| case.check(bless).unwrap_or_else(|e| vec![e]))
        .into_iter()
        .zip(&cases)
        .filter(|(wrong, _)| !wrong.is_empty())
        .map(|(wrong, case)| format!("{}/{}\n    {}", case.code, case.name, wrong.join("\n    ")))
        .collect();
    assert!(wrong.is_empty(), "{} of {} cases:\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

#[test]
fn every_registered_code_has_a_case_and_every_case_a_registered_code() {
    let cases = cases();
    let shown: BTreeSet<&str> = cases.iter().map(|c| c.code.as_str()).collect();
    let marked: BTreeSet<String> = cases.iter().flat_map(|c| c.marks().into_values().flatten()).collect();
    let (raised, reserved) =
        spec_lang_diag::CODES.split_once("\n## Reserved\n").expect("codes.md has a section Reserved");
    let (raised, reserved) = (codes(raised), codes(reserved));
    let no_case: Vec<_> = raised.difference(&shown).filter(|c| !NO_CASE.contains(*c)).collect();
    let too_early: Vec<_> = shown.intersection(&reserved).collect();
    let not_here: Vec<_> = NO_CASE.iter().filter(|c| shown.contains(*c) || marked.contains(**c)).collect();
    let no_code: Vec<_> = shown.iter().filter(|c| !raised.contains(*c) && !reserved.contains(*c)).collect();
    assert!(no_case.is_empty(), "codes of diag/codes.md without a case in src/golden/: {no_case:?}");
    assert!(too_early.is_empty(), "reserved codes with a case: move their rows in diag/codes.md up: {too_early:?}");
    assert!(not_here.is_empty(), "no program gets these: {not_here:?}");
    assert!(no_code.is_empty(), "directories of src/golden/ that name no code of diag/codes.md: {no_code:?}");
}

/// The code of each row of the tables in `text`.
fn codes(text: &str) -> BTreeSet<&str> {
    text.lines().filter_map(|line| Some(line.strip_prefix("| `")?.split_once('`')?.0)).collect()
}
