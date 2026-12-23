//! What two programs do differently as given, when and then, each with the test that says what the new one does. Whoever
//! changes behaviour on purpose has to write that test, and the smallest input for it is found already.

use super::answer::answers;
use super::ask::Duo;
use super::look::Found;
use super::{Difference, Sides, Witness};
use crate::Overlay;
use crate::edit::Request;
use crate::pin::{Pin, Pinned, Teller, only};
use crate::story::Line;
use crate::test::Trial;
use spec_lang_cache::Store;
use spec_lang_testing::Config;
use std::collections::BTreeSet;

/// A witness, told. Both answers were run as tests of their own program, and passed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retold {
    /// Given, where and when.
    pub lines: Vec<Line>,
    /// What the new program does.
    pub now: Vec<String>,
    /// What the old one did; `None` where no test of it says that.
    pub was: Option<Vec<String>>,
    /// The test of what the new one does, as a request to `edit`; `None` where a table has that row already.
    pub test: Option<Request>,
}

/// The answers of both programs, written down: nothing where a test cannot say it, or would show a labelled value.
pub(super) fn pinned(duo: &Duo<'_>, f: &Found) -> [Option<Pinned>; 2] {
    let Some(both) = answers(duo, f) else { return [None, None] };
    let pins = [Pin::of(duo.checked[0], &both[0]), Pin::of(duo.checked[1], &both[1])];
    if pins.iter().any(Pin::hides) { [None, None] } else { pins.map(|pin| pin.write()) }
}

impl Difference {
    /// Tells the witnesses that a test of the new program can say, and counts the others.
    pub fn retell(&mut self, sides: &Sides, config: Config, store: &Store) {
        let trial = Config { jobs: 1, digests: false, verdict_only: true, ..config };
        let store = store.trials();
        let teller = |i: usize| Teller {
            project: &sides.projects[i],
            program: &sides.loaded[i].program.prog,
            config: trial,
            store: &store,
        };
        let (old, new, none) = (teller(0), teller(1), Overlay::new());
        let mut all: Vec<&mut Witness> =
            self.changed.iter_mut().chain(&mut self.through).flat_map(|c| &mut c.witnesses).collect();
        let told = Trial::each(&all.iter().map(|w| w.pinned.clone()).collect::<Vec<_>>(), config.jobs, |[a, b]| {
            let b = b.as_ref()?;
            let now = new.told(&sides.unwritten, b).ok()?;
            let was = a.as_ref().and_then(|a| old.told(&none, a).ok()).map(|was| was.then);
            Some(Retold { lines: now.lines, now: now.then, was, test: None })
        });
        let mut names = BTreeSet::new();
        self.untold = Some(told.iter().filter(|x| x.is_none()).count());
        for (w, told) in all.iter_mut().zip(told) {
            let Some((told, pinned)) = told.zip(w.pinned[1].as_ref()) else { continue };
            // Two of them may go into the program one after the other.
            let name = new.free(pinned.name(), &names);
            let is_there = pinned.table().is_some() && pinned.check(new.program, "").is_some();
            let test = (!is_there).then(|| only(pinned.edit(&name)));
            names.insert(name);
            w.story = Some(Retold { test, ..told });
        }
    }
}
