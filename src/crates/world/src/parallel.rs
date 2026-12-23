//! One world per worker thread (decision 006): numbered runs of one check
//! spread over threads, results merged by run number, never by thread.
//!
//! Each run is a pure function of its number (its seed comes from the base
//! seed, the check's name and the number), so the merged result is the one
//! a single thread would give. Runs numbered above one that nothing can
//! outweigh are skipped, which is the parallel form of stopping there.

use crate::digest::{Digest, Record};
use crate::outcome::Weight;
use crate::stack::{spawn, with_stack};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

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
    let next = AtomicU32::new(0);
    let bound = AtomicU32::new(u32::MAX);
    let slots: Mutex<Vec<Option<RunResult<F, T>>>> = Mutex::new((0..n).map(|_| None).collect());
    let worker = || {
        let mut state = start();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n || i > bound.load(Ordering::Relaxed) {
                break;
            }
            let r = work(&mut state, i);
            if r.failure.as_ref().is_some_and(|f| weigh(f) == Weight::Failed) {
                bound.fetch_min(i, Ordering::Relaxed);
            }
            if let Ok(mut s) = slots.lock() {
                s[i as usize] = Some(r);
            }
        }
    };
    let jobs = jobs.clamp(1, n.max(1) as usize);
    if jobs == 1 {
        with_stack(worker);
    } else {
        // A worker the host has no thread for is one fewer; with none at all the runs happen here.
        let started = std::thread::scope(|s| (0..jobs).filter(|_| spawn(s, worker).is_ok()).count());
        if started == 0 {
            worker();
        }
    }
    let slots = slots.into_inner().unwrap_or_else(|e| e.into_inner());
    let mut tally = T::default();
    let mut digest = Some(Digest::default());
    let mut first: Option<(u32, F)> = None;
    for (i, slot) in (0..).zip(slots) {
        // Every run below the first that failed was taken and finished: runs
        // are handed out in order and only runs above it are skipped.
        let Some(r) = slot else { break };
        tally.add(r.tally);
        if let Some(f) = r.failure {
            let weight = weigh(&f);
            if first.as_ref().is_none_or(|(_, heaviest)| weight > weigh(heaviest)) {
                first = Some((i, f));
            }
            if weight == Weight::Failed {
                break;
            }
        }
        digest = digest.zip(r.record).map(|(mut digest, record)| {
            digest.add(&record);
            digest
        });
    }
    let digest = digest.filter(|_| first.is_none());
    Merged { first, tally, digest }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stack::{MAX_DEPTH, depth_limit};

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
