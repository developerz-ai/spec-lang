//! One world per worker thread (decision 006): numbered runs of one check
//! spread over threads, results merged by run number, never by thread.
//!
//! Each run is a pure function of its number (its seed comes from the base
//! seed, the check's name and the number), so the merged result is the one
//! a single thread would give. Runs numbered above one that nothing can
//! outweigh are skipped, which is the parallel form of stopping there.

use crate::digest::{Digest, Record};
use crate::outcome::Weight;
use crate::stack::{join, spawn, with_stack};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What the runs of a check count together: how many started lawful, what they reached.
pub trait Tally: Default + Send {
    /// Take in what a later run counted.
    fn add(&mut self, later: Self);
}

impl Tally for u32 {
    fn add(&mut self, later: Self) {
        *self += later;
    }
}

/// What one run gave: what it counted, a failure, if any, and its record when digests were asked for.
#[derive(Debug)]
pub struct RunResult<F, T = u32> {
    pub tally: T,
    pub failure: Option<F>,
    pub record: Option<Record>,
}

/// The merged outcome: the run that speaks for the check, the lowest-numbered of the heaviest, and the tally of runs
/// `0..=` it when it ended the search, else of all.
#[derive(Debug)]
pub struct Merged<F, T = u32> {
    pub first: Option<(u32, F)>,
    pub tally: T,
    /// Of the records of every run, in the runs' order; `None` when a run failed or gave no record.
    pub digest: Option<Digest>,
}

impl<F, T: Tally> Merged<F, T> {
    /// Of no runs.
    fn none() -> Self {
        Merged { first: None, tally: T::default(), digest: Some(Digest::default()) }
    }
}

/// [`decide`] where every failure weighs the same.
pub fn first_failure<S, F: Send>(
    n: u32,
    jobs: usize,
    start: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, u32) -> RunResult<F> + Sync,
) -> Merged<F> {
    decide(n, jobs, |_| Weight::Failed, start, work)
}

/// Run `work(state, 0..n)` on `jobs` threads with the deep stack. Each worker
/// has one state of its own from `start`; what a run gives must not depend on
/// the runs its worker did before.
pub fn decide<S, F: Send, T: Tally>(
    n: u32,
    jobs: usize,
    weigh: impl Fn(&F) -> Weight + Sync,
    start: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, u32) -> RunResult<F, T> + Sync,
) -> Merged<F, T> {
    let search = Search::of(n);
    let worker = || {
        let mut state = start();
        while let Some(i) = search.take(n) {
            search.ends(i, work(&mut state, i), &weigh);
        }
    };
    spread(jobs.min(n as usize), worker);
    search.merged()
}

/// `worker` on so many threads at once, one at least, each with the deep stack.
pub fn spread(threads: usize, worker: impl Fn() + Sync) {
    if threads <= 1 {
        return with_stack(worker);
    }
    // A worker the host has no thread for is one fewer; with none at all the work is done here.
    let started = std::thread::scope(|s| {
        let begun: Vec<_> = (0..threads).filter_map(|_| spawn(s, &worker).ok()).collect();
        let started = begun.len();
        begun.into_iter().for_each(join);
        started
    });
    if started == 0 {
        worker();
    }
}

/// What `of` gives for every item, in the items' order, on every core. A thread takes a lot of so many items at once, and
/// where there is no more than one lot no thread is begun.
pub fn each<T: Sync, U: Send>(items: &[T], lot: usize, of: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let lots: Vec<&[T]> = items.chunks(lot.max(1)).collect();
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    if cores.min(lots.len()) <= 1 {
        return with_stack(|| items.iter().map(&of).collect());
    }
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Vec<U>)>> = Mutex::new(Vec::with_capacity(lots.len()));
    spread(cores.min(lots.len()), || {
        while let Some((at, items)) = {
            let at = next.fetch_add(1, Ordering::Relaxed);
            lots.get(at).map(|items| (at, items))
        } {
            let gave = items.iter().map(&of).collect();
            done.lock().unwrap_or_else(PoisonError::into_inner).push((at, gave));
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_unstable_by_key(|(at, _)| *at);
    done.into_iter().flat_map(|(_, gave)| gave).collect()
}

/// `worker` on so many threads at once, one at least, each with the deep stack; `hears` is told here, on this one, what
/// they say, as it comes.
pub fn listen<T: Send>(threads: usize, worker: impl Fn(Sender<T>) + Sync, hears: impl FnMut(T)) {
    let (says, heard) = channel();
    std::thread::scope(|s| {
        let worker = &worker;
        let begin = |_: usize| {
            let says = says.clone();
            spawn(s, move || worker(says)).ok()
        };
        let begun: Vec<_> = (0..threads.max(1)).filter_map(begin).collect();
        // As above. What is said on this thread is heard when all of it is said.
        if begun.is_empty() {
            worker(says.clone());
        }
        drop(says);
        heard.into_iter().for_each(hears);
        begun.into_iter().for_each(join);
    });
}

/// The numbered runs of one check, for whoever has time for one of them. They are handed out in order, and so many as it
/// takes to know how the check ends.
#[derive(Debug)]
pub struct Search<F, T>(Mutex<Runs<F, T>>);

#[derive(Debug)]
struct Runs<F, T> {
    count: u32,
    next: u32,
    /// Taken, and not ended yet.
    open: u32,
    /// The lowest run that nothing can outweigh: none above it is begun.
    bound: Option<u32>,
    /// Those that ended before one below them did. Nothing is held for a run that nobody has begun.
    early: BTreeMap<u32, RunResult<F, T>>,
    /// What the runs below this number gave together.
    until: u32,
    merged: Merged<F, T>,
}

impl<F, T: Tally> Runs<F, T> {
    /// The run that would be taken next, if one is left.
    fn left(&self) -> Option<u32> {
        let is_left = self.next < self.count && self.bound.is_none_or(|bound| self.next <= bound);
        is_left.then_some(self.next)
    }

    /// Takes in every run that has none open below it, up to the first that nothing can outweigh.
    fn merge(&mut self, weigh: impl Fn(&F) -> Weight) {
        while self.bound.is_none_or(|bound| self.until <= bound)
            && let Some(run) = self.early.remove(&self.until)
        {
            let merged = &mut self.merged;
            merged.tally.add(run.tally);
            merged.digest = merged.digest.take().zip(run.record).map(|(mut digest, record)| {
                digest.add(&record);
                digest
            });
            if let Some(f) = run.failure
                && merged.first.as_ref().is_none_or(|(_, heaviest)| weigh(&f) > weigh(heaviest))
            {
                merged.first = Some((self.until, f));
            }
            self.until += 1;
        }
    }
}

impl<F, T: Tally> Search<F, T> {
    /// Of so many runs, none of them begun.
    pub fn of(count: u32) -> Self {
        let (early, merged) = (BTreeMap::new(), Merged::none());
        Search(Mutex::new(Runs { count, next: 0, open: 0, bound: None, early, until: 0, merged }))
    }

    fn runs(&self) -> MutexGuard<'_, Runs<F, T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next run for whoever asks, if there is one below `end`.
    pub fn take(&self, end: u32) -> Option<u32> {
        let mut runs = self.runs();
        let i = runs.left().filter(|i| *i < end)?;
        (runs.next, runs.open) = (i + 1, runs.open + 1);
        Some(i)
    }

    /// Run `i`, which was taken, gave this. `true` for the one that ends the search: every run that counts has ended, and
    /// no other is begun.
    pub fn ends(&self, i: u32, gave: RunResult<F, T>, weigh: impl Fn(&F) -> Weight) -> bool {
        let is_last = gave.failure.as_ref().is_some_and(|f| weigh(f) == Weight::Failed);
        let mut runs = self.runs();
        if is_last {
            runs.bound = Some(runs.bound.map_or(i, |bound| bound.min(i)));
        }
        runs.early.insert(i, gave);
        runs.merge(weigh);
        runs.open -= 1;
        runs.open == 0 && runs.left().is_none()
    }

    /// What all of them gave, once the search has ended. Nothing is left in it.
    pub fn merged(&self) -> Merged<F, T> {
        let mut merged = std::mem::replace(&mut self.runs().merged, Merged::none());
        merged.digest = merged.digest.filter(|_| merged.first.is_none());
        merged
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stack::{MAX_DEPTH, depth_limit};

    /// Runs that end in any order, by hand: the search is over once, when the last that counts has ended.
    #[test]
    fn a_search_ends_with_the_last_run_that_counts() {
        let gave = |failure| RunResult::<Weight> { tally: 1, failure, record: None };
        let ends = |search: &Search<Weight, u32>, i, failure| search.ends(i, gave(failure), |w| *w);
        let search = Search::of(6);
        assert_eq!(
            [2, 2, 2].map(|end| search.take(end)),
            [Some(0), Some(1), None],
            "none past the end that is asked for"
        );
        assert_eq!([6, 6, 6].map(|end| search.take(end)), [Some(2), Some(3), Some(4)]);
        assert!(!ends(&search, 3, Some(Weight::Failed)));
        assert_eq!(search.take(6), None, "5 is above one that nothing can outweigh");
        assert!(!ends(&search, 0, None) && !ends(&search, 4, None));
        assert!(!ends(&search, 2, Some(Weight::Failed)));
        assert!(ends(&search, 1, Some(Weight::Hole)), "every run up to the second has ended");
        let merged = search.merged();
        assert_eq!((merged.first, merged.tally), (Some((2, Weight::Failed)), 3));
    }

    #[test]
    fn what_each_item_gives_stands_in_the_order_of_the_items() {
        for lot in [0, 1, 7, 100, 101] {
            let items: Vec<usize> = (0..100).collect();
            assert_eq!(each(&items, lot, |i| i * 2), (0..100).map(|i| i * 2).collect::<Vec<_>>());
            assert_eq!(each(&[], lot, |i: &usize| *i), Vec::<usize>::new());
        }
    }

    #[test]
    fn the_lowest_failure_wins_whatever_the_threads() {
        for jobs in [1, 2, 8] {
            let m = first_failure(
                100,
                jobs,
                || (),
                |(), i| RunResult { tally: 1, failure: (i % 37 == 36).then_some(i), record: None },
            );
            assert_eq!(m.first, Some((36, 36)));
            assert_eq!(m.tally, 37);
        }
        let m = first_failure(10, 4, || (), |(), _| RunResult::<()> { tally: 2, failure: None, record: None });
        assert!(m.first.is_none());
        assert_eq!(m.tally, 20);
    }

    /// Every pair of outcomes, the lighter run first and last, whatever the threads.
    #[test]
    fn the_heaviest_run_decides_then_the_lowest() {
        let ends = [("B-FOREIGN", 0), ("F-BLOCKED", 1), ("F-TEST", 2), ("E-RUNTIME", 2), ("E-CLAIM", 2), ("E-GEN", 2)];
        for jobs in [1, 2, 8] {
            for (a, heavy_a) in ends {
                for (b, heavy_b) in ends {
                    let work = |(): &mut (), i| {
                        let failure = [(17, a), (60, b)].iter().find(|(at, _)| *at == i).map(|(_, code)| *code);
                        RunResult { tally: 1, failure, record: None }
                    };
                    let m = decide(100, jobs, |code| Weight::of(code), || (), work);
                    let (first, ran) = match (heavy_a, heavy_b) {
                        (2, _) => ((17, a), 18),
                        (_, 2) => ((60, b), 61),
                        (x, y) => (if y > x { (60, b) } else { (17, a) }, 100),
                    };
                    assert_eq!((m.first, m.tally), (Some(first), ran), "{a} then {b}, {jobs} threads");
                }
            }
        }
    }

    #[test]
    fn every_worker_has_its_own_state_and_the_deep_stack() {
        for jobs in [1, 3] {
            let m = first_failure(
                50,
                jobs,
                || 0,
                |seen, _| {
                    *seen += 1;
                    let failure = (depth_limit() != MAX_DEPTH || *seen > 50).then_some(());
                    RunResult { tally: 1, failure, record: None }
                },
            );
            assert!(m.first.is_none());
            assert_eq!(m.tally, 50);
        }
    }

    #[test]
    fn a_digest_is_of_the_runs_in_their_order_whatever_the_threads() {
        let line = |i: u32| {
            let mut r = Record::default();
            r.line(&i.to_string());
            r
        };
        let run = |jobs, given: fn(u32) -> bool, fails: fn(u32) -> bool| {
            first_failure(
                100,
                jobs,
                || (),
                |(), i| RunResult { tally: 0, failure: fails(i).then_some(()), record: given(i).then(|| line(i)) },
            )
            .digest
        };
        let mut all = Digest::default();
        (0..100).for_each(|i| all.add(&line(i)));
        for jobs in [1, 2, 8] {
            assert_eq!(run(jobs, |_| true, |_| false), Some(all));
            assert_eq!(run(jobs, |_| true, |i| i == 99), None, "a run failed");
            assert_eq!(run(jobs, |i| i != 50, |_| false), None, "a run gave no record");
        }
    }
}
