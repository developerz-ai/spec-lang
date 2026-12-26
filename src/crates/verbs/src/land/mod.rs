//! `land`: whether a change may go in. Its checks pass, and nothing the program guaranteed before is weaker without a
//! word of whoever changed it.
//!
//! | Module | Holds |
//! |---|---|
//! | `names` | the program of before, with the names of today |
//! | `weaker` | what the change means, declaration by declaration |
//! | `about`, `helpers` | what a check is about, and what it and a clause ask by |
//! | `cover` | what it means that something a check asks by is another one |
//! | `texts` | what the texts of two declarations say, before anybody has asked either |
//! | `parts` | whether a condition asks for less by its text: a part of an `and` is gone |
//! | `refusals` | what the clauses and the `fail`s of a program go by |
//! | `checks`, `more` | the checks that are gone or another, and whether one that reads otherwise asks for all it did |
//! | `open` | what somebody can do and see who calls: a new one beside one that refuses |
//! | `kept` | what the checks of before say of the program as it is now |
//! | `word` | what the commits of the change say of it |
//! | `tell`, `short` | the answer as text, Markdown and JSON |
//!
//! It reads git and writes nothing.

mod about;
mod checks;
mod cover;
mod helpers;
mod kept;
mod more;
mod names;
mod open;
mod parts;
mod refusals;
mod short;
mod tell;
mod texts;
mod weaker;
mod word;

pub use weaker::Weaker;
use weaker::{Leant, Sides};
pub use word::Word;

use crate::diff::{Guess, Named, NoSides, Which, diff};
use crate::test::Suite;
use crate::{Loaded, Overlay, Project, git};
use spec_lang_cache::{Store, Tested};
use spec_lang_ir::DeclRef;
use spec_lang_testing::{CheckResult, Config, Kind, Runner, Status, checks_of};
use spec_lang_types::Checked;
use spec_lang_wire::shown;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Whether a change may go in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Lands,
    /// Something is weaker, and nobody has said a word of it.
    Weaker,
    /// A check fails.
    Red,
}

/// What a change does to a program.
#[derive(Debug)]
pub struct Landing {
    /// What it goes into: `main (12a6ac3)`.
    pub base: String,
    /// The handle of the program there; `None` where there was none, or none that checks.
    pub before: Option<String>,
    pub suite: Suite,
    pub tested: Tested,
    /// The checks that are red, and were at the base.
    pub red_before: Vec<String>,
    pub weaker: Vec<Weaker>,
    /// What refuses more than it did, and nothing less.
    pub tighter: Vec<Weaker>,
    /// What it guarantees that it did not, in words.
    pub stronger: Vec<(Named, String)>,
    /// What one may do that it might not: use something else, fail otherwise, open another rule. It is no weaker for it.
    pub wider: Vec<(Named, String)>,
    /// What the lock file says to have another name now: the one it had, and the one it has.
    pub renamed: Vec<[String; 2]>,
    /// What is taken for one declaration that has another name now, though no lock file says so.
    pub taken: Vec<Guess>,
    /// What answers otherwise and refuses the same, with an input: `diff` shows more of them.
    pub answers: Vec<(Named, String)>,
    /// What reads otherwise and was not seen to answer otherwise, with how it was asked.
    pub same: Vec<(Named, String)>,
    /// Of which nobody can tell what its change means, with why.
    pub uncompared: Vec<(Named, String)>,
    /// What is written otherwise and may refuse less for all that its text says: runs are all that speaks for it.
    pub by_runs: BTreeSet<String>,
    /// What somebody can call now that goes round what another one refuses by: [`Landing::wider`] says how.
    pub round: BTreeSet<String>,
    /// Words about what is not weaker.
    pub unheard: Vec<Word>,
    /// The files that are judged as they are on disk, and that the last commit has otherwise.
    pub uncommitted: Vec<PathBuf>,
}

impl Landing {
    pub fn verdict(&self) -> Verdict {
        if !self.suite.green(&self.tested) {
            Verdict::Red
        } else if self.weaker.iter().any(|w| w.word.is_none()) {
            Verdict::Weaker
        } else {
            Verdict::Lands
        }
    }
}

/// The program at `root` as it is on disk, with what is `unwritten`, against where its history left `base`, a branch or a
/// commit.
pub fn land(root: &Path, base: &str, unwritten: &Overlay, config: Config) -> Result<Landing, NoSides> {
    let stopped = |which| move |stopped| NoSides::Stopped(which, Box::new(stopped));
    let project = Project::open(root).map_err(stopped(Which::New))?.with(unwritten).map_err(NoSides::Asked)?;
    let new = project.check(&Overlay::new()).map_err(stopped(Which::New))?;
    let commit = git::fork(project.dir(), base).map_err(NoSides::Asked)?;
    let (before, commit) = project.at(&commit).map_err(NoSides::Asked)?;
    let words = word::since(project.dir(), &commit).map_err(NoSides::Asked)?;
    // Whoever changed the program may have written what is kept of earlier runs, too: nothing here leans on it.
    let store = Store::Off;
    let mut suite = Suite::of(new, false);
    let mut tested = suite.run(config, &store);
    suite.explain(&project, &mut tested, config, &store, None);
    let mut landing = Landing {
        base: named(base, &commit),
        before: None,
        suite,
        tested,
        red_before: Vec::new(),
        weaker: Vec::new(),
        tighter: Vec::new(),
        stronger: Vec::new(),
        wider: Vec::new(),
        renamed: Vec::new(),
        taken: Vec::new(),
        answers: Vec::new(),
        same: Vec::new(),
        uncompared: Vec::new(),
        by_runs: BTreeSet::new(),
        round: BTreeSet::new(),
        unheard: Vec::new(),
        uncommitted: Vec::new(),
    };
    // Where all of the change stands uncommitted, nobody takes it for a commit.
    if git::commit(project.dir(), "HEAD").is_ok_and(|head| head != commit) {
        landing.uncommitted = project.uncommitted();
    }
    if !before.is_empty() {
        match before.check(&Overlay::new()) {
            Ok(old) => {
                landing.compare(&before, old, &project, config);
            }
            // There is nothing to hold the change against, and that is one more thing to say a word of.
            Err(why) => landing.weaker.push(Weaker::of_all(why.errors())),
        }
    }
    for (library, file) in project.foreign_files_that_differ(&landing.suite.loaded.program.prog, &commit) {
        let is = Named { decl: library, kind: "library".into(), at: String::new() };
        let why = format!("`{}` is another one: it is no spec-lang, and no check here runs it", shown(&file));
        landing.uncompared.push((is, why));
    }
    let decls: Vec<String> = landing.weaker.iter().map(|w| w.is.decl.clone()).collect();
    let mut then: BTreeMap<String, Option<(Loaded<Checked>, Leant)>> = BTreeMap::new();
    let now = &landing.suite.loaded;
    landing.unheard = word::give(&mut landing.weaker, words, &mut |word, w| {
        let there = then.entry(word.commit.clone()).or_insert_with(|| {
            let (there, _) = project.at(&word.commit).ok()?;
            let there = there.check(&Overlay::new()).ok()?;
            let leant = weaker::leant(&there, &decls);
            Some((there, leant))
        });
        w.is.decl == word::ALL || there.as_ref().is_some_and(|(there, leant)| w.stands(there, leant, now))
    });
    Ok(landing)
}

impl Landing {
    fn compare(&mut self, before: &Project, old: Loaded<Checked>, project: &Project, config: Config) {
        self.before = Some(old.index().program().to_string());
        let new = &self.suite.loaded;
        let (names, mut taken) = names::called(before, old, new);
        let difference = diff(&names.old, new, &[], config);
        // Who finds the program red need not look for it in the change.
        let mut runner = Runner::new(&names.old.program, config);
        // A row of a table is known by what it says: one that is new is red for the change, whatever else was red there.
        let mut there: BTreeMap<String, Vec<CheckResult>> = BTreeMap::new();
        let mut is_red = |now: &CheckResult| {
            let reds = there.entry(now.decl.clone()).or_insert_with(|| {
                let d = names.old.index().by_name(&now.decl).map(|e| checks_of(&names.old.program.prog, e.r));
                let ran = d.unwrap_or_default().into_iter().map(|c| runner.check(c).check);
                ran.filter(|was| was.status == Status::Fail).collect()
            });
            reds.iter().any(|was| was.kind == now.kind && (now.kind != Kind::Case || was.label == now.label))
        };
        let red = self.tested.report.checks.iter().filter(|c| c.status == Status::Fail);
        self.red_before = red.filter(|c| is_red(c)).map(|c| c.name.clone()).collect();
        let checks = &self.tested.report.checks;
        let passing = |decl: &str| checks.iter().filter(|c| c.decl == decl && c.status == Status::Pass).count();
        let blocked = checks.iter().filter(|c| c.blocked_by_foreign());
        let blocked = blocked.map(|c| (c.decl.clone(), passing(&c.decl))).collect();
        let sides = Sides { old: &names.old, new, project, warnings: &self.suite.warnings, blocked, config };
        // Which of several it is nobody can tell: what is lost against any of them is lost.
        let is_check = |g: &Guess| {
            let d = names.old.index().by_name(&g.then).map(|e| e.r);
            matches!(d, Some(DeclRef::Law(_) | DeclRef::Test(_)))
        };
        let unsure: Vec<&Guess> = taken.iter().filter(|g| !g.is_only && !is_check(g)).collect();
        let against: Vec<Option<Vec<Weaker>>> =
            unsure.iter().map(|g| weaker::against(&sides, &names.as_if(g)?.old, g, names.then(&g.then))).collect();
        let failed: BTreeSet<&str> =
            unsure.iter().zip(&against).filter(|(_, w)| w.is_none()).map(|(g, _)| g.then.as_str()).collect();
        let held: BTreeSet<String> =
            unsure.iter().filter(|g| !failed.contains(g.then.as_str())).map(|g| g.then.clone()).collect();
        match difference {
            Ok(difference) => {
                taken.retain(|g| g.is_only || g.then == g.now || held.contains(&g.then));
                let mut found = weaker::find(&sides, &difference, &taken);
                for g in &mut taken {
                    g.then = names.then(&g.then).to_string();
                }
                // One under the name that another had is called nothing new.
                taken.retain(|g| g.then != g.now);
                found.named(&taken);
                found.weaker.extend(against.into_iter().flatten().flatten());
                (self.weaker, self.tighter, self.stronger) = (found.weaker, found.tighter, found.stronger);
                (self.wider, self.answers, self.same) = (found.wider, found.answers, found.same);
                (self.uncompared, self.renamed, self.taken) = (found.uncompared, names.renamed, taken);
                (self.by_runs, self.round) = (found.by_runs, found.round);
            }
            // One of the two cannot begin, so nobody can ask both the same.
            Err(d) => self.weaker.push(Weaker::of_all(&[d])),
        }
    }
}

/// `main (12a6ac3)`.
fn named(base: &str, commit: &str) -> String {
    let short = commit.get(..7).unwrap_or(commit);
    if commit.starts_with(base) { short.into() } else { format!("{base} ({short})") }
}
