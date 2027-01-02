//! The runs of tasks that the world knows. Which of them may go on, sleep or are waited for is at hand, however many
//! there are and were: every change of a run goes through here.

use super::{Journal, Run, RunKey};
use spec_lang_world::table::Table;
use std::rc::Rc;

/// Those that live, and those that ended and whose key the program names (`@idempotent`).
#[derive(Clone, Debug, Default)]
pub struct Runs {
    all: Table<RunKey, Rc<Run>>,
    /// Those that may go on, by their number.
    awake: Table<(u64, RunKey), ()>,
    /// Those that sleep, by when that is over, then by their number.
    asleep: Table<(i128, u64, RunKey), ()>,
    /// A run and one that called it, for each call whose end nobody was told yet. Who called may have begun anew since.
    calls: Table<(RunKey, RunKey), ()>,
    /// How many have not ended.
    live: usize,
}

impl Runs {
    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn get(&self, key: &RunKey) -> Option<&Run> {
        self.all.get(key).map(Rc::as_ref)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&RunKey, &Run)> {
        self.all.iter().map(|(key, run)| (key, run.as_ref()))
    }

    /// How many have not ended.
    pub fn live(&self) -> usize {
        self.live
    }

    /// How many may go on now.
    pub fn awake(&self) -> usize {
        self.awake.len()
    }

    /// The `n`-th of those, by their number.
    pub fn nth_awake(&self, n: usize) -> Option<&RunKey> {
        self.awake.nth(n).map(|((_, key), ())| key)
    }

    pub fn is_one_asleep(&self) -> bool {
        !self.asleep.is_empty()
    }

    /// Until when the first of those that sleep does, and all that do until then, by their number.
    pub fn first_asleep(&self) -> impl Iterator<Item = (i128, &RunKey)> {
        let mut asleep = self.asleep.keys().map(|(at, _, key)| (*at, key)).peekable();
        let first = asleep.peek().map(|(at, _)| *at);
        asleep.take_while(move |(at, _)| Some(*at) == first)
    }

    /// In place of what was known under this key.
    pub fn insert(&mut self, key: RunKey, run: Run) {
        self.remove(&key);
        self.stands(&key, run.seq, Stands::of(&run));
        self.all.insert(key, Rc::new(run));
    }

    pub fn remove(&mut self, key: &RunKey) -> Option<Rc<Run>> {
        let run = self.all.remove(key)?;
        self.stood(key, run.seq, Stands::of(&run));
        Some(run)
    }

    /// `f` changes the run, and may change whether it goes on.
    pub fn change<T>(&mut self, key: &RunKey, f: impl FnOnce(&mut Run) -> T) -> Option<T> {
        let run = self.all.get_mut(key)?;
        let before = Stands::of(run);
        let gave = f(Rc::make_mut(run));
        let (after, run) = (Stands::of(run), run.clone());
        if before != after {
            self.stood(key, run.seq, before);
            self.stands(key, run.seq, after);
        }
        Some(gave)
    }

    /// What the attempt under way has done, to be written.
    pub fn journal(&mut self, key: &RunKey) -> Option<&mut Journal> {
        Some(Rc::make_mut(&mut Rc::make_mut(self.all.get_mut(key)?).journal))
    }

    /// A step of `caller` gives what `key` will come to.
    pub fn calls(&mut self, caller: RunKey, key: RunKey) {
        self.calls.insert((key, caller), ());
    }

    /// Who called `key`, and is told now.
    pub fn callers(&mut self, key: &RunKey) -> Vec<RunKey> {
        let of_key = self.calls.beginning(|(called, _)| called < key).take_while(|((called, _), ())| called == key);
        let callers: Vec<RunKey> = of_key.map(|((_, caller), ())| caller.clone()).collect();
        for caller in &callers {
            self.calls.remove(&(key.clone(), caller.clone()));
        }
        callers
    }

    /// The runs that live are gone.
    pub fn forget(&mut self) {
        let mut all = std::mem::take(&mut self.all);
        all.retain(|_, run| !run.lives());
        *self = Runs { all, ..Runs::default() };
    }

    fn stands(&mut self, key: &RunKey, seq: u64, s: Stands) {
        self.live += usize::from(s.lives);
        if s.is_awake {
            self.awake.insert((seq, key.clone()), ());
        }
        if let Some(due) = s.due {
            self.asleep.insert((due, seq, key.clone()), ());
        }
    }

    fn stood(&mut self, key: &RunKey, seq: u64, s: Stands) {
        self.live -= usize::from(s.lives);
        if s.is_awake {
            self.awake.remove(&(seq, key.clone()));
        }
        if let Some(due) = s.due {
            self.asleep.remove(&(due, seq, key.clone()));
        }
    }
}

/// What the tables beside a run are made from.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Stands {
    lives: bool,
    is_awake: bool,
    due: Option<i128>,
}

impl Stands {
    fn of(run: &Run) -> Stands {
        Stands { lives: run.lives(), is_awake: run.is_awake(), due: run.due }
    }
}
