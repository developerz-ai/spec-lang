//! `land`: whether a change may go in. Its checks pass, and nothing the program guaranteed before is weaker without a
//! word of whoever changed it.
//!
//! | Module | Holds |
//! |---|---|
//! | `weaker` | what is weaker, declaration by declaration |
//! | `kept` | what the checks of before say of the program as it is now |
//! | `word` | what the commits of the change say of it |
//! | `tell` | the answer as text, Markdown and JSON |
//!
//! It reads git and writes nothing.

mod kept;
mod tell;
mod weaker;
mod word;

pub use weaker::Weaker;
pub use word::Word;

use crate::diff::{Named, NoSides, Which, diff};
use crate::test::Suite;
use crate::{Loaded, Overlay, Project, git};
use spec_lang_cache::{Store, Tested};
use spec_lang_testing::Config;
use spec_lang_types::Checked;
use std::path::Path;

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
    pub weaker: Vec<Weaker>,
    /// What it guarantees that it did not, in words.
    pub stronger: Vec<(Named, String)>,
    /// How many declarations answer otherwise and are no weaker for it: `diff` shows them.
    pub answers: usize,
    /// Words about what is not weaker.
    pub unheard: Vec<Word>,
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
    suite.explain(&project, &mut tested, config, &store, false);
    let mut landing = Landing {
        base: named(base, &commit),
        before: None,
        suite,
        tested,
        weaker: Vec::new(),
        stronger: Vec::new(),
        answers: 0,
        unheard: Vec::new(),
    };
    if !before.is_empty() {
        match before.check(&Overlay::new()) {
            Ok(old) => landing.compare(&old, &project, config),
            // There is nothing to hold the change against, and that is one more thing to say a word of.
            Err(why) => landing.weaker.push(Weaker::of_all(why.errors())),
        }
    }
    landing.unheard = word::give(&mut landing.weaker, words);
    Ok(landing)
}

impl Landing {
    fn compare(&mut self, old: &Loaded<Checked>, project: &Project, config: Config) {
        self.before = Some(old.index().program().to_string());
        let new = &self.suite.loaded;
        match diff(old, new, &[], config) {
            Ok(difference) => {
                let found = weaker::find(old, new, project, &difference, &self.suite.warnings, config);
                let is_weaker = |decl: &str| found.weaker.iter().any(|w| w.is.decl == decl);
                let differ = difference.changed.iter().chain(&difference.through).filter(|c| !c.witnesses.is_empty());
                self.answers = differ.filter(|c| !is_weaker(&c.is.decl)).count();
                (self.weaker, self.stronger) = (found.weaker, found.stronger);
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
