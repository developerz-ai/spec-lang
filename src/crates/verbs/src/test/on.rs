//! The same checks as a target's code: printed, built and run by its toolchain, each compared with what the interpreter
//! gave (`docs/idea/11-backends-and-parity.md`, Parity).

use super::Suite;
use crate::build::{self, Target};
use crate::doctor::{APPS_RUN, RUN_ELSEWHERE};
use crate::{Project, Reply};
use spec_lang_cache::{Cache, Store, Tested};
use spec_lang_diag::Diag;
use spec_lang_syntax::SourceMap;
use spec_lang_testing::{CheckResult, Config, Status};
use spec_lang_wire::{Json, Object, shown};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// How the checks of a report went as a target's code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parity {
    pub target: &'static str,
    /// Where the printed project is.
    pub dir: PathBuf,
    /// Checks that ended the same, and saw the same when they passed.
    pub same: usize,
    pub diverges: Vec<Divergence>,
    /// Checks neither side could run to their end.
    pub not_transferable: Vec<String>,
}

/// A bug of the backend or of the interpreter, never of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divergence {
    pub check: String,
    pub here: String,
    pub there: String,
}

/// Why nothing was compared.
#[derive(Debug)]
pub enum NoParity {
    /// The target does not take the program.
    Refused(Vec<Diag>),
    Broken(String),
}

impl From<String> for NoParity {
    fn from(why: String) -> Self {
        NoParity::Broken(why)
    }
}

/// Compare a report that has digests with the same checks as `target`'s code.
pub fn on(project: &Project, suite: &Suite, tested: &Tested, target: Target) -> Result<Parity, NoParity> {
    if !APPS_RUN {
        return Err(RUN_ELSEWHERE.to_string().into());
    }
    let cache = Cache::of_user()?;
    let place = cache.workshop(&project.place(), target.name);
    let at = |e: io::Error| format!("{}: {e}", shown(&place));
    fs::create_dir_all(&place).map_err(at)?;
    // One at a time builds here.
    let _held = held(&place.join(".lock")).map_err(at)?;
    let dir = place.join("tests");
    let built = build::tests(&suite.loaded, target, &dir, &Store::On(cache));
    if !built.errors.is_empty() {
        return Err(NoParity::Refused(built.errors));
    }
    let there = run(&dir, &tested.report.config)?;
    Ok(compared(&tested.report.checks, &there, target.name, dir))
}

fn held(path: &Path) -> io::Result<File> {
    let file = File::options().create(true).append(true).open(path)?;
    file.lock()?;
    Ok(file)
}

/// What each check of the printed project said: its status, and its digest when it passed.
type Said = BTreeMap<String, String>;

fn run(dir: &Path, c: &Config) -> Result<Said, String> {
    let program = dir.join("bin/test");
    let mut test = Command::new(&program);
    test.current_dir(dir);
    let counts = [("--runs", c.runs), ("--traces", c.traces), ("--steps", c.steps), ("--prefix", c.prefix)];
    test.args(["--seed", &c.seed.to_string()]);
    counts.iter().for_each(|(flag, n)| {
        test.args([*flag, &n.to_string()]);
    });
    let output = test.output().map_err(|e| format!("{}: {e}", shown(&program)))?;
    let lines = String::from_utf8_lossy(&output.stdout);
    let said: Option<Said> = lines.lines().filter(|l| !l.is_empty()).map(line).collect();
    // A red check makes it exit 1, so only what it printed tells a run from a failed build.
    said.filter(|said| !said.is_empty()).ok_or_else(|| {
        let why = String::from_utf8_lossy(&output.stderr);
        let last: Vec<&str> = why.lines().rev().take(20).collect();
        format!("{} gave no report:\n{}", shown(&program), last.into_iter().rev().collect::<Vec<_>>().join("\n"))
    })
}

fn line(line: &str) -> Option<(String, String)> {
    let said = Json::parse(line).ok()?;
    let text = |key: &str| said.get(key).and_then(Json::as_str);
    Some((text("check")?.to_string(), ended(text("status")?, text("digest"))))
}

fn ended(status: &str, digest: Option<&str>) -> String {
    digest.map_or(status.to_string(), |d| format!("{status} {d}"))
}

fn compared(checks: &[CheckResult], there: &Said, target: &'static str, dir: PathBuf) -> Parity {
    let mut parity = Parity { target, dir, same: 0, diverges: Vec::new(), not_transferable: Vec::new() };
    for c in checks {
        let here = ended(&c.status.as_str().to_lowercase(), c.digest.map(|d| d.to_string()).as_deref());
        match there.get(&c.name) {
            Some(there) if *there != here => {
                parity.diverges.push(Divergence { check: c.name.clone(), here, there: there.clone() });
            }
            Some(_) if c.status == Status::Blocked => parity.not_transferable.push(c.name.clone()),
            Some(_) => parity.same += 1,
            None => parity.diverges.push(Divergence { check: c.name.clone(), here, there: "nothing".into() }),
        }
    }
    parity
}

/// Whether nothing diverges, and that is known.
pub fn agree(on: &Result<Parity, NoParity>) -> bool {
    on.as_ref().is_ok_and(|parity| parity.diverges.is_empty())
}

/// The reply of the run that was compared, and what came of it.
pub fn with_parity(mut reply: Reply, target: Target, on: &Result<Parity, NoParity>, sources: &SourceMap) -> Reply {
    let said = match on {
        Ok(parity) => parity.json(),
        Err(why) => {
            let why = match why {
                NoParity::Broken(why) => why.clone(),
                NoParity::Refused(errors) => {
                    errors.iter().for_each(|d| {
                        reply.diagnostics.push(d, sources);
                    });
                    "it does not take the program".into()
                }
            };
            Object::new().set("target", target.name).set("why", why)
        }
    };
    reply.ok &= agree(on);
    reply.with("on", said)
}

impl Parity {
    fn json(&self) -> Object {
        let differ = |d: &Divergence| Object::new().set("check", &d.check).set("here", &d.here).set("there", &d.there);
        Object::new()
            .set("target", self.target)
            .set("dir", shown(&self.dir))
            .set("same", self.same)
            .set("diverges", self.diverges.iter().map(differ).collect::<Json>())
            .set("notTransferable", &self.not_transferable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spec_lang_testing::{Evidence, Kind, Took};

    fn check(name: &str, status: Status, digest: Option<&str>) -> CheckResult {
        CheckResult {
            module: String::new(),
            name: name.into(),
            decl: name.into(),
            kind: Kind::Test,
            label: String::new(),
            status,
            evidence: Evidence::Example,
            diag: None,
            digest: digest.map(|d| d.parse().unwrap()),
            earlier: false,
            unmet: Vec::new(),
            vacuous: false,
            took: Took::default(),
            case: None,
            pending: Vec::new(),
            micros: 0,
        }
    }

    #[test]
    fn a_check_is_the_same_only_when_both_saw_the_same() {
        let (a, b) = ("00000000000000aa", "00000000000000bb");
        let here = [
            check("equal", Status::Pass, Some(a)),
            check("other values", Status::Pass, Some(a)),
            check("other verdict", Status::Pass, Some(a)),
            check("both fail", Status::Fail, None),
            check("nobody runs", Status::Blocked, None),
            check("runs there", Status::Blocked, None),
            check("missing", Status::Pass, Some(a)),
        ];
        let there = [
            format!(r#"{{"check":"equal","status":"pass","digest":"{a}"}}"#),
            format!(r#"{{"check":"other values","status":"pass","digest":"{b}"}}"#),
            r#"{"check":"other verdict","status":"fail"}"#.into(),
            r#"{"check":"both fail","status":"fail"}"#.into(),
            r#"{"check":"nobody runs","status":"blocked"}"#.into(),
            format!(r#"{{"check":"runs there","status":"pass","digest":"{a}"}}"#),
        ];
        let there: Said = there.iter().map(|l| line(l).unwrap()).collect();
        let parity = compared(&here, &there, "rust", PathBuf::new());
        assert_eq!(parity.same, 2);
        assert_eq!(parity.not_transferable, ["nobody runs"]);
        let differ: Vec<_> = parity.diverges.iter().map(|d| (d.check.as_str(), d.there.as_str())).collect();
        let passes = |d: &str| format!("pass {d}");
        let wanted = [
            ("other values", passes(b)),
            ("other verdict", "fail".into()),
            ("runs there", passes(a)),
            ("missing", "nothing".into()),
        ];
        assert_eq!(differ, wanted.iter().map(|(c, t)| (*c, t.as_str())).collect::<Vec<_>>());
    }
}
